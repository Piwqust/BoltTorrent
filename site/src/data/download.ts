// The page Download: the files with their published sums, what to do with each, and what is true of each system. Facts come from docs/INSTALL.md and docs/SERVER.md.
import release from './release.json';
import { site } from './site';

const mb = (n: number) => (n / 1e6).toFixed(1) + ' MB';
const kinds: [RegExp, string][] = [[/setup\.exe$/, 'Windows, installer'], [/\.zip$/, 'Windows, portable'], [/macos-arm64/, 'Mac, Apple silicon'], [/macos-x86_64/, 'Mac, Intel'], [/universal/, 'Mac, both kinds in one'],
  [/^bolttorrent-linux-x86_64\.AppImage$/, 'Linux, AppImage'], [/^bolttorrent-linux-arm64\.AppImage$/, 'Linux, AppImage for ARM'], [/^bolttorrent-linux-x86_64\.deb$/, 'Linux, .deb'], [/^bolttorrent-linux-arm64\.deb$/, 'Linux, .deb for ARM'], [/^bolttorrent-linux-x86_64\.rpm$/, 'Linux, .rpm'], [/^bolttorrent-linux-arm64\.rpm$/, 'Linux, .rpm for ARM'], [/^bolttorrent-linux-x86_64\.flatpak$/, 'Linux, .flatpak'], [/^bolttorrent-linux-arm64\.flatpak$/, 'Linux, .flatpak for ARM'],
  [/^bolttorrent-linux-x86_64\.tar\.gz$/, 'Linux, archive with install.sh'], [/^bolttorrent-linux-arm64\.tar\.gz$/, 'Linux, the archive for ARM'], [/^bolttorrent-server-linux-x86_64\.tar/, 'The server without a window'], [/^bolttorrent-server-linux-arm64\.tar/, 'The server for ARM'], [/^bolttorrent-server-linux-x86_64-static/, 'The server for a router'], [/^bolttorrent-server-linux-arm64-static/, 'The server for a router with ARM']];
/** Every file of the release, in the order of the table. */
export const files = kinds.map(([re, kind]) => { const f = release.files.find((x) => re.test(x.name))!; return { ...f, kind, mb: mb(f.size), href: `${site.repo}/releases/download/v${release.version}/${f.name}` }; });

export type Sys = 'windows' | 'mac' | 'linux' | 'server';
const named = (name: string) => { const f = release.files.find((x) => x.name === name); if (!f) throw new Error(`release.json has no ${name}`); return { id: name, name, href: `${site.repo}/releases/download/v${release.version}/${name}`, mb: `${Math.round(f.size / 1e6)} MB` }; };
const pair = (base: string, end: string) => [{ t: 'x86-64', ...named(`${base}-x86_64${end}`) }, { t: 'ARM', ...named(`${base}-arm64${end}`) }];
/** What is offered for each system: one large button or two, and the other files in rows. `after` names what to do next (see below) */
export const offers: Record<Sys, { t: string; d: string; big: { t: string; d: string; after: string; file: ReturnType<typeof named> }[]; rows: { t: string; d: string; after: string; files: { t?: string; id: string; name: string; href: string; mb: string }[] }[] }> = {
  windows: { t: 'Windows', d: 'Windows 10 or 11, 64-bit.', big: [{ t: 'Download for Windows', d: 'The installer, for your user only. No administrator rights', after: 'setup', file: named('bolttorrent-setup.exe') }],
    rows: [{ t: 'Portable .zip', d: 'Unpack and run. Its list stays in the folder beside it, and you replace the files yourself.', after: 'zip', files: [named(`bolttorrent-${release.version}-windows-x64.zip`)] }] },
  mac: { t: 'Mac', d: 'macOS 13 or later. The Apple menu, About This Mac, names a chip or a processor.', big: [{ t: 'Apple silicon', d: 'Your chip is an Apple M1 or later', after: 'dmg', file: named('bolttorrent-macos-arm64.dmg') }, { t: 'Intel', d: 'Your processor is an Intel', after: 'dmg', file: named('bolttorrent-macos-x86_64.dmg') }],
    rows: [{ t: 'Both kinds in one', d: 'For a drive that goes from one Mac to another.', after: 'dmg', files: [named('bolttorrent-macos-universal.dmg')] }] },
  linux: { t: 'Linux', d: 'On 64-bit ARM uname -m says aarch64.', big: [{ t: 'AppImage', d: 'One file for x86-64, nothing to install. It updates itself', after: 'appimage', file: named('bolttorrent-linux-x86_64.AppImage') }, { t: 'AppImage for ARM', d: 'The same for a 64-bit ARM processor', after: 'appimage', file: named('bolttorrent-linux-arm64.AppImage') }],
    rows: [{ t: '.deb', d: 'Debian, Ubuntu, Mint', after: 'deb', files: pair('bolttorrent-linux', '.deb') }, { t: '.rpm', d: 'Fedora, RHEL, AlmaLinux', after: 'rpm', files: pair('bolttorrent-linux', '.rpm') }, { t: '.flatpak', d: 'Any distribution with Flatpak', after: 'flatpak', files: pair('bolttorrent-linux', '.flatpak') }, { t: '.tar.gz', d: 'Everything else, with install.sh', after: 'tar', files: pair('bolttorrent-linux', '.tar.gz') }] },
  server: { t: 'Server', d: 'Without a window, for a NAS, a mini PC or a Raspberry Pi. You manage it from a browser.', big: [],
    rows: [{ t: 'Linux without Docker', d: 'A program and a service file for systemd', after: 'server', files: pair('bolttorrent-server-linux', '.tar.gz') }, { t: 'For a router', d: 'One file that needs nothing from the system. It starts on Alpine too', after: 'server', files: pair('bolttorrent-server-linux', '-static.tar.gz') }] },
};
export const docker = ['docker run -d --name bolttorrent --restart unless-stopped \\', '  -p 8080:8080 -p 51413:51413 -p 51413:51413/udp \\', '  -v "$PWD/config:/config" -v "$PWD/downloads:/downloads" \\', '  ghcr.io/piwqust/bolttorrent'];
/** What to do with a file once it is here. {file} is its name */
const OPEN = ['Allow it in the firewall', 'If Windows asks. Then other peers can connect to you.'], MENU = ['Open it from the menu', 'BoltTorrent stands there with its icon.'], NEW = ['A new version', 'BoltTorrent tells you when one is out. Then you install its package over this one.'];
export const after: Record<string, [t: string, d: string][]> = {
  setup: [['Open it', 'It installs for your user only and puts a shortcut into the Start menu.'], ['More info, then Run anyway', 'Windows warns about every new file without a paid signature.'], OPEN as [string, string]],
  zip: [['Unpack it, run bolttorrent.exe', 'Nothing is installed. The files stay where you unpack them.'], ['More info, then Run anyway', 'Windows warns about every new file without a paid signature.'], OPEN as [string, string]],
  dmg: [['Drag it into Applications', 'Open the disk image first. The folder is beside the icon.'], ['Open it, and let macOS stop it', 'Then System Settings, Privacy & Security, Open Anyway.'], ['Say yes, if it asks', 'To incoming connections, and to devices on the local network.']],
  appimage: [['Allow it to run', 'In its properties: Executable as a program.'], ['Open it', 'Leave the file where it can stay. It updates itself in that place.'], ['Put it into the menu', 'Settings, General: let it open .torrent files. Then it stands in the menu with its icon.']],
  deb: [['Install it', 'sudo apt install ./{file}'], MENU as [string, string], NEW as [string, string]],
  rpm: [['Install it', 'sudo dnf install ./{file}'], MENU as [string, string], NEW as [string, string]],
  flatpak: [['Install it', 'flatpak install --user ./{file}'], MENU as [string, string], NEW as [string, string]],
  tar: [['Unpack it, run ./install.sh', 'It goes into ~/.local for you alone, without administrator rights.'], MENU as [string, string], NEW as [string, string]],
  server: [['Unpack it and start bolttorrent-server', 'It answers on port 8080.'], ['Look into its log', 'The first password is there. Sign in as admin.'], ['Set a password', 'The page asks for it at the top.']],
};

export const terminal = [
  { os: 'windows', t: 'PowerShell', c: 'Get-FileHash .\\bolttorrent-setup.exe', d: 'Prints the sum in capitals. They mean the same.' },
  { os: 'mac', t: 'Terminal', c: 'shasum -a 256 bolttorrent-macos-arm64.dmg', d: 'For an Intel Mac the file is bolttorrent-macos-x86_64.dmg.' },
  { os: 'linux', t: 'Linux', c: 'sha256sum bolttorrent-linux-x86_64.AppImage', d: 'For ARM the name ends in arm64.' },
  { os: 'both', t: 'GitHub CLI', c: 'gh attestation verify bolttorrent-setup.exe --repo Piwqust/BoltTorrent', d: 'Shows that the file was built by the repository itself.' },
];

type Fact = { t: string; d: string }; // d: plain HTML
export const facts: Record<Sys, Fact[]> = {
  windows: [
    { t: 'It needs', d: 'Windows 10 or 11, 64-bit, and a graphics adapter with Direct3D 11: the window is drawn on the GPU.' },
    { t: 'The program', d: '<code>%LOCALAPPDATA%\\Programs\\BoltTorrent</code>, a Start menu shortcut and an entry in Settings, Apps.' },
    { t: 'Your list', d: '<code>%APPDATA%\\bolttorrent</code>, with your settings. Both survive updates and uninstalling.' },
    { t: 'Updates', d: 'It looks twice a day and fetches a new version in the background. It installs it as you quit, as you start, or while the window has been hidden for ten minutes with nothing downloading. A portable copy only tells you.' },
    { t: 'Repairing', d: 'Run the installer again. It updates, repairs, changes the options or uninstalls, and lists what it is about to change.' },
    { t: 'Removing', d: 'Settings, Apps, BoltTorrent. Your list and settings stay unless you tick “Also delete my list and settings”. Then they go to the Recycle Bin.' },
    { t: 'From a script', d: '<code><span>bolttorrent-setup.exe</span> <span>--install</span> <span>--quiet</span></code>. The rest is under <code><span>--help</span></code>, with the exit codes.' },
  ],
  mac: [
    { t: 'It needs', d: 'macOS 13 or later, on Apple silicon or Intel.' },
    { t: 'The program', d: 'Your Applications folder. You drag it there from the disk image.' },
    { t: 'Your list', d: '<code>~/Library/Application Support/BoltTorrent</code>, with your settings.' },
    { t: 'Updates', d: 'It looks twice a day, fetches a new version in the background and puts it in place as you quit or start. Only in Applications can it do that. If a new version does not start, the previous one comes back.' },
    { t: 'Closing', d: 'The red button only hides the window, and a click in the Dock brings it back. ⌘Q quits.' },
    { t: 'Removing', d: 'Quit it and drag it to the Trash.' },
  ],
  linux: [
    { t: 'It needs', d: 'Ubuntu 20.04, Debian 12, RHEL 8, Fedora, Arch or anything newer, on x86-64 or 64-bit ARM, with Wayland or X11. Without a graphics card it draws on the processor.' },
    { t: 'The program', d: 'The AppImage is one file, wherever you put it. Leave it in a folder you may write to, such as <code>~/Applications</code>: it updates itself there.' },
    { t: 'Your list', d: '<code>~/.local/share/bolttorrent</code>, with your settings. Both survive updates and removing the program.' },
    { t: 'Updates', d: 'The AppImage looks twice a day, fetches a new version in the background and takes its place as you quit or start. If the new one does not start, the old one comes back. A copy from a package tells you that a version is out.' },
    { t: 'Packages', d: '<code><span>sudo apt install</span> <span>./bolttorrent-linux-x86_64.deb</span></code> or <code><span>sudo dnf install</span> <span>./bolttorrent-linux-x86_64.rpm</span></code>, or <code><span>flatpak install --user</span> <span>./bolttorrent-linux-x86_64.flatpak</span></code>. For everything else there is an archive with <code>install.sh</code>.' },
    { t: 'In the menu', d: 'Let the AppImage open .torrent files in Settings, General, and it stands in the menu with its icon. The packages do that at once.' },
    { t: 'No tray icon', d: 'GNOME shows none without the extension <a href="https://extensions.gnome.org/extension/615/appindicator-support/">AppIndicator Support</a>. Until then the close button minimises the window.' },
    { t: 'Removing', d: 'Delete the file, or remove the package.' },
  ],
  server: [
    { t: 'It needs', d: 'Docker, or Linux on x86-64 or 64-bit ARM. On Windows and on a Mac the app is the server too: start it with <code>--server</code>.' },
    { t: 'The page', d: '<code>http://&lt;address of the server&gt;:8080</code>. VueTorrent, Sonarr, Radarr and phone apps connect there as to qBittorrent.' },
    { t: 'The password', d: 'The first one is in the log: sign in as <code>admin</code>. Until you set your own, every start makes another.' },
    { t: 'Your list', d: 'In the folder <code>config</code>, with the settings. Keep a copy of it.' },
    { t: 'Whose files they are', d: 'In Docker it runs as user 1000, and both folders have to belong to that user.' },
    { t: 'Updates', d: '<code><span>docker compose pull</span> <span>&amp;&amp; docker compose up -d</span></code>. The log tells when a version is out.' },
    { t: 'Removing', d: '<code>docker rm -f bolttorrent</code>. Your two folders stay.' },
  ],
};

export const source: Record<'windows' | 'mac' | 'linux', { need: string; lines: { c: string; d: string }[] }> = {
  windows: { need: 'You need Rust with the MSVC toolchain, the Visual Studio 2022 Build Tools with the Windows SDK, and CMake on the PATH.', lines: [
    { c: 'git clone https://github.com/Piwqust/BoltTorrent', d: 'the source' },
    { c: 'cargo build --release -p bolttorrent-desktop', d: 'the program' },
    { c: 'powershell -ExecutionPolicy Bypass -File tools\\make-setup.ps1', d: 'the installer, with the program inside' },
  ] },
  mac: { need: 'You need Xcode 26 or later, and Rust.', lines: [
    { c: 'git clone https://github.com/Piwqust/BoltTorrent', d: 'the source' },
    { c: 'tools/mac/build.sh', d: 'the app, for this Mac' },
    { c: 'tools/mac/build.sh --dmg', d: 'a disk image' },
    { c: 'tools/mac/install.sh', d: 'puts it into Applications and starts it' },
  ] },
  linux: { need: 'You need Rust, CMake and a few libraries. On Ubuntu 24.04 a script in the source installs them.', lines: [
    { c: 'git clone https://github.com/Piwqust/BoltTorrent', d: 'the source' },
    { c: 'tools/linux/ci-setup.sh build', d: 'the libraries, on Ubuntu' },
    { c: 'cargo build --release -p bolttorrent-desktop', d: 'the program' },
    { c: 'tools/linux/build-packages.sh', d: 'the AppImage, the packages and the server' },
  ] },
};
