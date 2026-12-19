# What to photograph for 2.4.0: tools\release-media.ps1 -Version 2.4.0
@{
    # name = the options of tools\gpui-shots.ps1; "WxH|" in front: a window of another size (1200x800 otherwise)
    Stills = @{
        "table"    = "scenario=plain&view=table&theme=light"
        "settings" = "960x700|scenario=plain&open=settings&section=downloads&theme=light"
        "fixes"    = "1120x740|scenario=troubles&open=fixes&theme=dark&appearance={'text_size':125}"
    }
    # Act, Span, Flags: tools\gpui-film.ps1; Size: the window, 1120x740 otherwise. Pointer: where the drawn pointer goes
    # ("<ms> x,y [click]"). Places are in the window's own pixels. Text: the size of the text, in percent.
    Films  = @{
        "stats" = @{
            Act     = "300 stats; 2200 click 464,73; 4400 click 532,73; 6600 click 416,73"
            Pointer = "0 640,200; 2200 464,73 click; 4400 532,73 click; 6600 416,73 click"
            Span    = "1100-8200"
            Flags   = "--scenario plain --theme dark"
        }
        "chart" = @{
            Act     = "1500 click 262,82; 2600 move 280,210; 2900 click 280,210; 3500 move 468,242; 5200 click 262,82; 6300 move 280,274; 6600 click 280,274; 7200 move 468,242"
            Pointer = "0 380,130; 1500 262,82 click; 2900 280,210 click; 3600 380,130; 5200 262,82 click; 6600 280,274 click; 7300 380,130"
            Span    = "700-9600"
            Flags   = "--scenario plain --theme light"
            Text    = 125
        }
    }
}
