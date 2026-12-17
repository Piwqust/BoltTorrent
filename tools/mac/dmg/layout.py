"""Where everything stands in the window of the disk image, in points from its left upper corner. `draw.py` draws the
background by it and `make.py` tells Finder."""

WIDTH = 720
VIEW = 460              # what is seen under the title bar; Finder's path bar, if it is on, takes the lowest 28
TITLE = 32              # the title bar of macOS 26 and later (28 before): Finder counts it into the window's height
PICTURE = (960, 780)    # the picture goes on to the right and below: a window made larger shows no bare ground

ICON = 160
TEXT = 13
APP = (190, 196)        # the middles of the icons
LINK = (530, 196)
TAG = (118, 297, 26)    # the tags under the names: width, middle (measured in Finder), height
MIDDLE = (360, 248, 250, 124)   # level ground between the names: its middle, width and height
CAPTION = (360, 366, 560, 124)  # and for the words
WORDS_AT = 388
BELOW = (360, 590)      # for a file that only those see who have hidden files shown
