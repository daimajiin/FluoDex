# Minerals — collection network

The **Minerals** item in the left navigation opens a graph of the active
collection, not the reference Catalog. The graph is generated from specimen
records locally and does not change the database.

## How statistics are calculated

- A node is a mineral name found in the primary mineral or the secondary
  minerals fields. Leading/trailing whitespace, repeated internal whitespace
  and case are ignored when grouping names. Different actual spellings and
  different mineral species are kept separate.
- A specimen containing a given mineral contributes one count to that node,
  even if the primary and secondary fields repeat it.
- Every pair of distinct minerals recorded in the same specimen contributes
  one to its edge. Two minerals merely being present elsewhere in the
  collection does not create an edge.
- Additional names (aliases) and variety descriptions are not interpreted as
  additional mineral species. Primary and secondary minerals have equal
  weight for this analysis.
- Label size and edge width grow logarithmically with count to keep both common
  and rare minerals legible. Exact counts appear in tooltips and selection
  details.

For example, one Calcite specimen with Fluorite and Willemite, and another
Fluorite specimen with Calcite, result in Calcite and Fluorite counts of 2,
Willemite count of 1, a Calcite–Fluorite connection of 2, and the two Willemite
connections of 1.

## Using the network

- Drag the canvas to pan; use the mouse wheel or +/− to zoom, and **Fit graph**
  to return to the overview.
- Search a name to show its matches and immediate neighbors. Clear the query
  to restore the full network.
- Click a name to highlight its links and see the exact association counts and
  collection specimens that contain it. Click an associated mineral to inspect
  it, or a specimen button to open its card.
- The initial layout is deterministic, with weighted attraction and collision
  avoidance for up to 240 visible minerals. Larger visible sets use bounded
  non-overlapping packing; searching reduces the layout to a local network.
- Changes to specimens invalidate the cached graph. Changing the active
  collection resets the graph and its selection, without moving or copying
  any database or photos.

No database migration or internet connection is required.
