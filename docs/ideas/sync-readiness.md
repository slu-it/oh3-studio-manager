# Idea: what syncing or merging data between clients still needs

Not decided. Ids are UUIDv7 made by the app (ADR 0011), so rows made on different clients never collide. That is only
the first step: before data can move to an external database or be synced/merged between several clients, each of
these needs a sync design first (which side is the source of truth, online or offline merging, how often):

- **Deletes are hard deletes.** A deleted studio's row is gone, so a client that syncs later cannot tell "deleted
  elsewhere" from "never seen here" and would bring it back. Needs tombstones or a deleted marker (with the time), and
  a rule for when they may be purged. Customers and bookings have one now (`archived_at`, ADR 0014) and are never
  deleted; studios, entry types and single entries still are.
- **The order is one shared `position` per row.** Two clients reordering at the same time rewrite the same positions,
  and merging them gives duplicates or gaps. Options: fractional indexing (a position between two neighbours, so a
  move changes one row), or an order per client or per user.
- **No change tracking.** Rows carry no created/updated time, version or author, and there is no change log, so a sync
  cannot find what changed since the last one without comparing everything.
- **No conflict rules.** Two clients renaming the same studio: last writer wins (needs comparable clocks or versions)
  or a merge that asks the user. Rename against delete needs its own rule.
- **Backups of two clients in one folder.** Two Macs writing backups into one synced folder would prune each other's
  interval and exit files, as retention counts every file of a kind in the folder (ADR 0024). Needs the client in the
  file name, or a folder per client.

Open: whether syncing is wanted at all, and with what (a server database, a file the clients share, peer to peer);
which of the above the first version needs.
