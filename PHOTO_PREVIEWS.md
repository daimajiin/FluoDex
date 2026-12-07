# FluoDex photo previews

FluoDex keeps every imported original photograph unchanged.

For each original photo it creates a JPEG preview with a maximum edge of 512 pixels and quality 82. Preview files are stored under the specimen's `photos/.thumbnails/` folder, using the original photo's unique filename.

- New photos receive a preview when they are saved.
- On launch, existing collections are checked and missing previews are generated.
- The gallery loads the small preview file, not the original image.
- The specimen detail viewer decodes the original photograph and scales it for the on-screen view.
- Deleting a photo also deletes its preview; deleting a specimen removes its complete data folder, including its preview cache.

No database migration is required for previews. Preview paths are derived from the existing original-photo paths, so the SQLite schema is unchanged.
