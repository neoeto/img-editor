## ADDED Requirements

### Requirement: Open image file for editing
The system SHALL allow the user to open a local image file (PNG, JPEG, or WebP) as the base layer of a new document. The opened image becomes the read-only base layer; its pixel dimensions define the document canvas size.

#### Scenario: Open a PNG with alpha
- **WHEN** the user opens a PNG file that contains an alpha channel
- **THEN** the system decodes it into an RGBA pixel buffer and loads it as the base layer, preserving alpha values

#### Scenario: Open a JPEG (no alpha)
- **WHEN** the user opens a JPEG file
- **THEN** the system decodes it into an RGBA buffer with fully opaque alpha (255) for every pixel and loads it as the base layer

#### Scenario: Unsupported format
- **WHEN** the user attempts to open a file whose format is not PNG, JPEG, or WebP
- **THEN** the system rejects the file and shows an error indicating the unsupported format

### Requirement: Normalize loaded images to RGBA
The system SHALL normalize every opened image to an 8-bit RGBA pixel buffer regardless of source format or bit depth, so that all downstream selection, compositing, and alpha-erase logic operates on a uniform representation.

#### Scenario: Grayscale source
- **WHEN** the user opens a grayscale image
- **THEN** the system converts it to RGBA (R=G=B=gray, A=255) before loading it as the base layer

#### Scenario: 16-bit source downscaled
- **WHEN** the user opens a 16-bit-per-channel image
- **THEN** the system converts it to 8-bit-per-channel RGBA before loading it as the base layer

### Requirement: Export composited result
The system SHALL allow the user to export the composited document to a file in PNG, JPEG, or WebP format.

#### Scenario: Export to PNG preserves alpha
- **WHEN** the user exports to PNG after applying an alpha-erase adjustment layer
- **THEN** the exported PNG preserves the resulting alpha channel

#### Scenario: Export to JPEG flattens alpha
- **WHEN** the user exports to JPEG
- **THEN** the system composites the document over an opaque background (default white) and writes a JPEG with no alpha channel

### Requirement: Warn on alpha-lossy export with transparent content
The system SHALL warn the user when exporting to an alpha-lossy format (JPEG) while the composited result contains non-opaque pixels, because alpha-erase edits would be permanently lost.

#### Scenario: JPEG export with transparency present
- **WHEN** the user chooses JPEG export and the composited result has any pixel with alpha < 255
- **THEN** the system warns that transparency will be lost and asks the user to confirm or choose PNG/WebP instead

#### Scenario: JPEG export with no transparency
- **WHEN** the user chooses JPEG export and every composited pixel is fully opaque
- **THEN** the export proceeds with no alpha-loss warning
