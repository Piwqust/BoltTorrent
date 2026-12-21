# What to photograph for 2.5.0: tools\release-media.ps1 -Version 2.5.0
# Paths here are from the repository's folder: waking.json and comment.json arrange Classic for two films,
# wild-coasts.torrent is a made-up torrent like the one of issue #15 (its names in CP1251 with name.utf-8 beside them).
@{
    # name = the options of tools\gpui-shots.ps1; "WxH|" in front: a window of another size (1200x800 otherwise)
    Stills = @{
        "gate"      = "scenario=plain&theme=light&open=gate&src=tools\release-art\2.5.0\wild-coasts.torrent"
        "usefolder" = "scenario=plain&theme=dark&open=usefolder&pick=openstreetmap"
    }
    # Act, Span, Flags: tools\gpui-film.ps1; Size: the window, 1120x740 otherwise. Pointer: where the drawn pointer goes
    # ("<ms> x,y [click]"). Places are in the window's own pixels. Text: the size of the text, in percent.
    Films  = @{
        # a list of 3163 that wakes up: one more download a second, then the checks of 40 (--scenario waking)
        "waking" = @{
            Span  = "300-10800"
            Size  = "972x648"
            Flags = "--scenario waking --look classic --theme light --layout tools\release-art\2.5.0\waking.json"
        }
        "checks" = @{
            Act     = "1500 menu 250,334; 2600 move 321,598; 3100 click 321,598"
            Pointer = "0 470,250; 1500 250,334 click; 2600 321,598; 3100 321,598 click"
            Span    = "1000-5800"
            Size    = "1200x800"
            Flags   = "--scenario checks --theme dark"
        }
        "onebyone" = @{
            Act     = "1800 click 893,496"
            Pointer = "0 700,420; 1800 893,496 click"
            Span    = "900-4300"
            Size    = "972x648"
            Flags   = "--scenario plain --theme light --open settings --section downloads --settings-show jump:set-move-completed-files"
            Text    = 125
        }
        "sort" = @{
            Act     = "1300 click 918,401; 2400 click 922,539; 3700 click 981,401; 4000 move 1100,650"
            Pointer = "0 1060,640; 1300 918,401 click; 2400 922,539 click; 3700 981,401 click; 4000 1100,650"
            Span    = "800-5400"
            Size    = "1200x800"
            Flags   = "--scenario plain --theme light --pick kdenlive --open details --tab 2"
            Text    = 125
        }
        "comment" = @{
            Act     = "1700 menu 200,643; 2900 move 275,710; 3900 move 298,747"
            Pointer = "0 380,560; 1700 200,643 click; 2900 275,710; 3900 298,747"
            Span    = "1000-5000"
            Size    = "972x860"
            Flags   = "--look classic --mode air --pick 18.01 --theme dark --layout tools\release-art\2.5.0\comment.json"
            Text    = 125
        }
        "journal" = @{
            Act     = "1200 move 1000,385; 2000 move 1148,383; 2500 click 1148,383"
            Pointer = "0 1060,560; 1200 1000,385; 2000 1148,383; 2500 1148,383 click"
            Span    = "700-4800"
            Size    = "1200x800"
            Flags   = "--mode air --theme dark --pick blender --open details --tab 6"
            Text    = 125
        }
    }
}
