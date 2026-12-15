FluoDex is a desktop application for cataloging and managing collections of fluorescent minerals.

<img width="1698" height="1075" alt="432" src="https://github.com/user-attachments/assets/1f166741-9796-47af-94e7-3ac14d9fd608" />


The application helps mineral collectors organize specimens, document their properties, store photographs under different UV wavelengths, and track their geographical origins.

Features

    Specimen Management — add, edit, and organize mineral specimens with unique IDs.
    
    Photo Gallery — store multiple photographs per specimen, categorized by UV wavelength, with automatic thumbnail generation.
    
    Mineral Catalog — built-in reference catalog with mineral names and fluorescence colors at different wavelengths.
    
    Interactive Offline Map — visualize specimen origins on a world map, from country-level locations to individual mines and quarries.
    
    Mineral Properties — track radioactivity, toxicity, hygroscopicity, and other characteristics.
    
    Acquisition Records — record purchase dates, sellers, prices, and currencies.
    
    Dashboard — overview of the collection, including specimen and photograph statistics.
    
    Local Storage — collection data and photographs are stored locally, without requiring cloud services.

### New in 1.2.27

- Fixed Rust borrow error E0499 in specimen details by saving color-tag changes after both detail columns have been drawn.

### New in 1.2.26

- **Personal color tags:** open a specimen to select one of seven Finder-style color dots, or right-click its Gallery card. Clicking the active color again or choosing **Clear** removes the tag. Tags are also available in the add/edit form. Gallery cards display a matching colored border and dot; List rows display the color too. Tags are saved per specimen in the local database and are independent of UV fluorescence colors in the reference Catalog. Existing specimens start without a tag.
- **Mountain ranges:** enable or disable **Mountains** in the collection map or origin picker. The offline overlay shows generalized ridge axes and mountain symbols for major mountain ranges, with labels appearing as zoom increases. These are schematic approximations, not elevation data or precise range boundaries.
