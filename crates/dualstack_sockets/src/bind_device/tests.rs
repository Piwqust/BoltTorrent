use std::{net::SocketAddr, time::Duration};

use network_interface::{NetworkInterface, NetworkInterfaceConfig};
use tokio::time::timeout;

use crate::{BindDevice, ConnectOpts, Error, tcp_connect};

pub fn find_localhost_name() -> String {
    let nics = NetworkInterface::show().unwrap();
    nics.into_iter()
        .find(|nic| nic.addr.iter().any(|a| a.ip().is_loopback()))
        .map(|nic| nic.name)
        .expect("expected to find loopback interface")
}

const TIMEOUT: Duration = Duration::from_secs(1);

#[cfg(not(windows))]
#[tokio::test]
async fn test_bind_to_device() {
    let bd_name = find_localhost_name();
    println!("localhost interface name: {bd_name}");
    let bd = BindDevice::new_from_name(&bd_name).expect("expected to create BindDevice");
    println!("bd: {bd:?}");
    let test_addr: SocketAddr = "1.1.1.1:80".parse().unwrap();
    let res = timeout(
        TIMEOUT,
        tcp_connect(
            test_addr,
            ConnectOpts {
                bind_device: Some(&bd),
                ..Default::default()
            },
        ),
    )
    .await;
    assert!(!matches!(res, Ok(Ok(_))), "expected an error through loopback");
}

#[cfg(windows)]
mod windows_tests {
    use super::*;
    use crate::{BindOpts, TcpListener, UdpSocket, list_adapters};
    use socket2::{Domain, Protocol, Socket, Type};

    /// The loopback pseudo-adapter stands in for the VPN adapter: it is always present
    /// and has a real IPv4 address.
    fn loopback() -> BindDevice {
        BindDevice::new_from_name(&find_localhost_name()).expect("loopback adapter")
    }

    #[test]
    fn missing_adapter_is_an_error_not_a_fallback() {
        match BindDevice::new_from_name("definitely-not-an-adapter-xyz") {
            Err(Error::AdapterNotFound(_)) => {}
            other => panic!("expected AdapterNotFound, got {other:?}"),
        }
    }

    #[test]
    fn adapters_are_listed() {
        let all = list_adapters().unwrap();
        assert!(all.iter().any(|a| a.ipv4.iter().any(|ip| ip.is_loopback())));
    }

    #[test]
    fn unicast_if_is_set_on_the_socket() {
        let bd = loopback();
        let s = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP)).unwrap();
        bd.bind_sref(&s, false).unwrap();
        assert_eq!(BindDevice::pinned_index(&s, false).unwrap(), bd.index().get());
    }

    #[tokio::test]
    async fn wildcard_listener_is_bound_to_adapter_address_only() {
        let bd = loopback();
        let l = TcpListener::bind_tcp(
            "0.0.0.0:0".parse().unwrap(),
            BindOpts {
                request_dualstack: false,
                device: Some(&bd),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(l.bind_addr().ip(), std::net::IpAddr::V4(bd.ipv4().unwrap()));
        let u = UdpSocket::bind_udp(
            "0.0.0.0:0".parse().unwrap(),
            BindOpts {
                request_dualstack: false,
                device: Some(&bd),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(u.bind_addr().ip(), std::net::IpAddr::V4(bd.ipv4().unwrap()));
    }

    #[tokio::test]
    async fn foreign_bind_address_is_refused() {
        let bd = loopback();
        let res = UdpSocket::bind_udp(
            "192.0.2.77:0".parse().unwrap(),
            BindOpts {
                request_dualstack: false,
                device: Some(&bd),
                ..Default::default()
            },
        );
        assert!(matches!(res, Err(Error::AddrNotOnAdapter { .. })));
    }

    #[tokio::test]
    async fn outgoing_connection_uses_adapter_source_address() {
        let bd = loopback();
        let l = TcpListener::bind_tcp(
            "0.0.0.0:0".parse().unwrap(),
            BindOpts {
                request_dualstack: false,
                device: Some(&bd),
                ..Default::default()
            },
        )
        .unwrap();
        let port = l.bind_addr().port();
        let target = SocketAddr::new(bd.ipv4().unwrap().into(), port);
        let accept = tokio::spawn(async move { l.accept().await });
        let c = timeout(
            TIMEOUT,
            tcp_connect(
                target,
                ConnectOpts {
                    bind_device: Some(&bd),
                    ..Default::default()
                },
            ),
        )
        .await
        .expect("timeout")
        .expect("connect");
        assert_eq!(c.local_addr().unwrap().ip(), std::net::IpAddr::V4(bd.ipv4().unwrap()));
        let (_s, peer) = accept.await.unwrap().unwrap();
        assert_eq!(peer.ip(), std::net::IpAddr::V4(bd.ipv4().unwrap()));
    }
}
