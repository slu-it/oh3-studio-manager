OH3 Studio Manager
==================

Desktop app for OH3 Studios to manage their data. This is an unsigned test build.

Start
-----
Run the program from a terminal or your file manager:

    ./oh3-studio-manager

It needs a graphical session (X11 or Wayland), OpenGL or Vulkan drivers, and a
glibc as new as Ubuntu 24.04's (2.39) or newer.

Your data
---------
The database lives in $XDG_DATA_HOME/oh3-studio-manager, which is
~/.local/share/oh3-studio-manager if XDG_DATA_HOME is not set.
Back that folder up before trying new versions.

Note
----
This is a test build: it is not signed and not installed anywhere; delete the
folder to remove the program (your data folder stays).
