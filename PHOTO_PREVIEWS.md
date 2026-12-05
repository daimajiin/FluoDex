# FluoDex photo previews

FluoDex keeps every imported original photograph unchanged.

For each original image it creates a JPEG preview with a maximum edge of
512 pixels and quality 82. Preview files are stored under the specimen's
`photos/.thumbnails/` folder, using the original photo's unique filename.

- New photos receive a preview when they are imported or saved.
- On launch, existing collections are checked and any missing previews
  are generated automatically in a background thread.
- The collection gallery loads only the preview file, not the original image.
- The specimen detail viewer still reads the original photo, but asks Qt to
  decode it at a maximum edge of 2400 pixels, which is sufficient for the
  on-screen viewer and avoids loading the full camera resolution.
- Deleting a photo also deletes its preview. Deleting a specimen removes the
  whole specimen folder, including its preview cache.

No database migration is required. Preview paths are derived from the
existing original-photo paths, so the existing SQLite schema is unchanged.
