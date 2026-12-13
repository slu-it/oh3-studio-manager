# Idea: dialog role for the modals

Not decided. egui's `Modal` reports no Dialog or AlertDialog role named by its title, so a screen reader does not
announce the studio sheet or the delete confirmation as a dialog. Both would profit.

A fix needs an AccessKit node (role Dialog or AlertDialog, labelled with the title) on the modal's area. The titles
stay plain labels until then, so the page heading remains the only Heading in the window.

Related: ADR 0009 (forms and confirmations), `docs/features/studios.md`.
