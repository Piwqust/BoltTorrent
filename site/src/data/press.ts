// What others wrote about BoltTorrent: the sheet /press/. Every line was read at its address on 1 January 2027. A quote that was not in English is translated;
// `by` says in which language it stands there. Left out: MacPip, whose card says the Mac version is notarized, and it is not.
export type Said = { who: string; at: string; href: string; day: string; by?: string; q: string };
const x = (id: string) => `https://x.com/i/status/${id}`, yt = (id: string) => `https://www.youtube.com/watch?v=${id}`;

/** The three that most people saw stand large, at the top. `lit` is what the marker goes over. */
export const large: (Said & { lit: [string, string, string] })[] = [
  { who: 'rammcodes_', at: 'Threads', href: 'https://www.threads.com/@rammcodes_/post/DhLtHEOjhYa', day: '20 December 2026', q: '', lit: ['Someone finally cooked a', 'fast & modern', 'BitTorrent client in Rust.'] },
  { who: 'jaywcjlove', at: 'X', href: x('2134568428426199225'), day: '20 December 2026', by: 'Chinese', q: 'Like qBittorrent, but more modern in design, and it runs faster too.', lit: ['', '', ''] },
  { who: 'huacnlee', at: 'X', href: x('2134853635020583351'), day: '21 December 2026', q: 'Another great app built with GPUI Kit.', lit: ['', '', ''] },
];

export const groups: { id: string; t: string; items: Said[] }[] = [
  { id: 'articles', t: 'Articles', items: [
    { who: 'WinCore', at: 'wincore.ru', href: 'https://www.wincore.ru/programs/8633-bolttorrent-sovremennyy-menedzher-zagruzok-v-duhe-qbittorrent.html', day: '22 December 2026', by: 'Russian', q: 'Written in Rust, it works fast and brings the figures in its window up to date in a flash.' },
    { who: 'Softking', at: 'softking.com.tw', href: 'https://www.softking.com.tw/categories/6/249/', day: '23 December 2026', by: 'Chinese', q: 'Worth a try for heavy users who want to move over from qBittorrent. But the project is very young, and time has yet to show how stable it is.' },
    { who: 'Qijiku', at: 'qijiku.com', href: 'https://www.qijiku.com/bolttorrent/', day: '23 December 2026', by: 'Chinese', q: 'What sets it apart is the native window, the smooth move and the page for a remote qBittorrent.' },
    { who: 'IlPunto.AI', at: 'ilpunto-ai.it', href: 'https://ilpunto-ai.it/en/news/bolttorrent-is-a-bittorrent-client-compatible-with-qbittorrent-s-web-api', day: '24 December 2026', q: 'BoltTorrent is a BitTorrent client compatible with qBittorrent’s Web API. Written by an AI, as the page itself says.' },
    { who: 'Stringers', at: 'stringers.io', href: 'https://stringers.io/en/github/gh_Piwqust__BoltTorrent.html', day: '24 December 2026', q: '“Like qBittorrent, but more modern” makes it instantly clear. Also written by an AI, and not always kind.' },
  ] },
  { id: 'posts', t: 'Posts', items: [
    { who: 'hker2021', at: 'HKEPC', href: 'https://www.hkepc.com/forum/viewthread.php?fid=10&tid=2780138', day: 'December 2026', by: 'Chinese', q: 'It takes very little memory, it has many features, and what matters more, it looks good.' },
    { who: 'lemonrider_', at: 'X', href: x('2134917596185252287'), day: '21 December 2026', by: 'Thai', q: 'A new torrent client, made in Rust. I tried it, and it is good.' },
    { who: 'clxymox', at: 'X', href: x('2135335380442345535'), day: '22 December 2026', by: 'French', q: 'A serious alternative to qBittorrent for those who want it smoother.' },
    { who: 'Linwzot', at: 'X', href: x('2135246454193061989'), day: '22 December 2026', by: 'Chinese', q: 'A tool like qBittorrent, only with a more modern look, and faster.' },
    { who: 'laomaidev', at: 'X', href: x('2135672511543353812'), day: '23 December 2026', by: 'Chinese', q: 'If you run a pile of torrents in qBittorrent and find its window old, have a look at this one.' },
    { who: 'GitHub избранное', at: 'MAX', href: 'https://max.ru/channel_github/AaLFyspeevY', day: 'December 2026', by: 'Russian', q: 'The order of downloads is changed by dragging the rows.' },
  ] },
  { id: 'videos', t: 'Videos', items: [
    { who: 'Learn with Abrar', at: 'YouTube', href: yt('-RlZqcenFkU'), day: '25 December 2026', q: 'The fast qBittorrent alternative with a VPN kill switch. 15 minutes.' },
    { who: 'akshayfyp', at: 'Instagram', href: 'https://www.instagram.com/reel/DhPhVZuNu8V/', day: 'December 2026', by: 'Hindi', q: 'Say goodbye to old and boring torrent clients.' },
    { who: 'LookOnThisGit', at: 'YouTube', href: yt('TUAZvNIndvY'), day: '22 December 2026', q: 'This fast Rust torrent client has a built-in VPN… Half a minute.' },
    { who: 'shakil', at: 'YouTube', href: yt('leXRaT0WD_A'), day: '22 December 2026', q: 'Seed your torrents only through a VPN. Half a minute.' },
    { who: 'wei Feng', at: 'YouTube', href: yt('GWPeUsT7r80'), day: '22 December 2026', by: 'Chinese', q: 'Thousands of torrents without a stutter. One of five open source projects in a minute.' },
    { who: 'Tools Trends', at: 'YouTube', href: yt('Cpcws8hhGmo'), day: '29 December 2026', q: 'It acts like qBittorrent, but it isn’t. Half a minute.' },
  ] },
];

/** Lists and catalogs that have it. Only the name: each describes it in its own words. */
export const lists: [string, string][] = [
  ['OSSDrop', 'https://ossdrop.com/tool/bolttorrent'], ['Rustyard', 'https://rustyard.store/apps/bolttorrent/'], ['GPUI Kit', 'https://gpui-kit.com/apps/bolttorrent/'],
  ['AppImageHub', 'https://appimage.github.io/BoltTorrent/'], ['Awesome Rust Apps', 'https://github.com/jaywcjlove/awesome-rust-apps'], ['Awesome GPUI', 'https://github.com/zed-industries/awesome-gpui'],
  ['RepoCloud', 'https://repocloud.io/details/bolttorrent/'], ['SoftRack', 'https://software.ljhboard.cn/software/bolttorrent'], ['TheBestApplications', 'https://thebestapplications.com/app.php?slug=bolttorrent'],
  ['LibHunt', 'https://www.libhunt.com/r/BoltTorrent'], ['starwire', 'https://starwire.foo/open-source/self-hosted/'], ['GitNova', 'https://gitnova.dev/en/r/Piwqust/BoltTorrent'],
  ['TopRepos', 'https://toprepos.dev/fr/repositories/1498726184'], ['gitmanual', 'https://gitmanual.com/Piwqust/BoltTorrent'], ['Repo Hot', 'https://repo.tkeyzone.com/r/Piwqust/BoltTorrent/'],
];
