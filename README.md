FluoDex is a desktop application for cataloging and managing collections of fluorescent minerals.

<img width="1698" height="1075" alt="432" src="https://github.com/user-attachments/assets/1f166741-9796-47af-94e7-3ac14d9fd608" />


The application helps mineral collectors organize specimens, document their properties, store photographs under different UV wavelengths, and track their geographical origins.

Features

    Specimen Management — add, edit, and organize mineral specimens with unique IDs.
    
    Photo Gallery — store multiple photographs per specimen, categorized by UV wavelength, with automatic thumbnail generation.
    
    Mineral Catalog — complete Fluomin mineral-name list with previously recorded UV colors.

    Minerals — interactive network of mineral frequencies and co-occurrences in the active collection.
    
    Interactive Offline Map — visualize specimen origins on a world map, from country-level locations to individual mines and quarries.
    
    Mineral Properties — track radioactivity, toxicity, hygroscopicity, and other characteristics.
    
    Acquisition Records — record purchase dates, sellers, prices, and currencies.
    
    Dashboard — overview of the collection, including specimen and photograph statistics.
    
    Local Storage — collection data and photographs are stored locally, without requiring cloud services.

### New in 1.2.35

- **Expanded mineral catalog:** 1,153 unique names including the complete Fluomin
  list and the retained legacy name Spinel (one duplicate Lizardite spelling
  was combined). All earlier UV colors are retained; new names have no invented
  color values. Catalog rows are virtualized and autocomplete uses the full list.
- **Minerals:** interactive collection-specific word cloud / network. Mineral
  names grow with specimen count; links thicken with shared specimen count.
  Search by name, drag to pan, scroll or use +/− to zoom, and click a name to
  inspect its associated minerals and open its specimen cards. Primary and
  secondary mineral fields are counted once per specimen; aliases and variety
  descriptors are not counted as separate mineral associations.
- No database schema changes. The network updates after collection edits and
  resets on collection switching. See MINERAL_NETWORK.md.

### New in 1.2.34

- **Self-contained Windows x64 runtime:** Windows MSVC release builds link the
  C runtime statically using the target-specific Cargo configuration in
  `.cargo/config.toml`. A compile-time guard prevents accidentally removing
  the flag; GitHub Actions checks normal and delay-loaded DLL imports with
  DUMPBIN before packaging to prevent accidental dependencies on versioned
  Visual C++ Redistributable DLLs such as VCRUNTIME140.dll. Linux and macOS
  build settings and collection data formats are unchanged.

### New in 1.2.33

- **Independent collection folders:** Settings → Data Storage can open an
  existing collection, create a new empty one, return to the default folder,
  or reopen a recent collection. Switching is immediate after confirmation;
  it never copies, moves, merges or overwrites databases or photographs.
  Existing folders are never silently recreated if a drive is unavailable.
- The active collection path and Mountains visibility are saved in a
  separate per-user preferences file, shared by both map screens.
- Collection opening checks database and directory write access and reports
  failures while preserving the previous active collection. At startup an
  unavailable collection opens a recovery screen with alternative choices.
  See COLLECTION_STORAGE.md for usage and paths.

### New in 1.2.32

- **Reliable release artifact transfer:** all three platform packages now
  use standard ZIP-backed Actions artifacts with distinct transfer names.
  The publishing job downloads each into a separate directory, checks
  filenames and sizes, validates the archives and verifies the checksums
  before publishing. Missing packages now produce explicit error messages.
  Application code and bundled data are unchanged.

### New in 1.2.31

- **Linux x64 release builds:** GitHub Actions now packages a native Linux
  executable in a portable tar.gz archive in addition to Windows and macOS.
- **Automatic GitHub Releases:** pushing a `v*` tag builds all three
  platforms, verifies the archives and publishes them with generated release
  notes and SHA-256 checksums. Manual workflow runs produce downloadable
  build artifacts without publishing a release. See GITHUB_ACTIONS.md.
- The displayed application version now follows Cargo.toml directly.

### New in 1.2.30

- **Less crowded mountain map:** hills and mountain illustrations are now
  distributed using deterministic, irregular point sampling instead of a
  dense regular grid. At comparable detail levels there are approximately
  three to four times fewer symbols. A minimum separation reduces crowding,
  and fine detail is added around existing anchors as you zoom. The
  geographic terrain footprint and four height classes remain unchanged.
  Both map screens use the new offline symbol levels.

### New in 1.2.29

- **Vintage ink-style mountain artwork:** the geographic terrain footprint
  introduced in 1.2.28 is retained, with a subtler sepia wash. Small rounded
  hill strokes, irregular mountain profiles, open faces, dark-map-adapted
  ink shading and larger high mountain groups replace faceted geometric icons.
  The original sprite atlas includes six variants for each of four height
  classes. Each symbol is selected deterministically from the same
  elevation-derived terrain cells. The map remains fully offline.

### New in 1.2.28

- **Illustrated offline mountain terrain:** the map now shades the geographic
  extent of rugged terrain derived from real elevation data (GMT / SRTM15+)
  and places small rounded hills and progressively taller illustrated
  mountain symbols directly on those areas. More detail appears as the map
  is zoomed. The Mountains switch works on both map screens. Terrain and
  symbols are generalized from the five-arc-minute grid, not exact survey
  boundaries. All personal color tags and existing records are unchanged.

### New in 1.2.27

- Fixed Rust borrow error E0499 in specimen details by saving color-tag changes after both detail columns have been drawn.

### New in 1.2.26

- **Personal color tags:** open a specimen to select one of seven Finder-style color dots, or right-click its Gallery card. Clicking the active color again or choosing **Clear** removes the tag. Tags are also available in the add/edit form. Gallery cards display a matching colored border and dot; List rows display the color too. Tags are saved per specimen in the local database and are independent of UV fluorescence colors in the reference Catalog. Existing specimens start without a tag.
- **Mountain ranges:** enable or disable **Mountains** in the collection map or origin picker. The offline overlay shows generalized ridge axes and mountain symbols for major mountain ranges, with labels appearing as zoom increases. These are schematic approximations, not elevation data or precise range boundaries.
