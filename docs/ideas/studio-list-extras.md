# Idea: more ways to reorder studios

Not decided. Studios are reordered by dragging a row's grip on the Studios page (`features/studios.md`, Reorder).
Left out of that first version:
- **Keyboard reorder:** move the focused row up or down with a key combination (for example Alt+Up/Down, as macOS
  lists do), so the order can be changed without a pointer and with a screen reader. The grip would become a Tab stop
  then.
- **Autoscroll while dragging:** with more studios than fit on the screen, a drag near the scroll area's top or bottom
  edge scrolls the page, so a studio can be moved further than one screen. Today the user drops it at the edge, scrolls
  and drags again.
- **Reorder in the sidebar:** drag the studio rows in the sidebar's Studios submenu as well.

Open: which key combination fits the platforms (macOS, Linux); how fast autoscroll runs and how it is tested without a
fixed sleep (egui's time per frame); whether sidebar rows need a visible grip or a long press.
