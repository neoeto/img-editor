## ADDED Requirements

### Requirement: Composite layer stack to output pixels
The system SHALL produce a composited RGBA pixel buffer by starting from the base layer and applying each visible adjustment layer in stack order, each layer's effect modulated by its mask, yielding the pixels used for both display and export.

#### Scenario: No adjustment layers
- **WHEN** the document has only the base layer
- **THEN** the composited output equals the base layer pixel-for-pixel

#### Scenario: Hidden layers skipped
- **WHEN** the document has visible and hidden adjustment layers
- **THEN** compositing applies only the visible layers, in order, and ignores hidden ones

### Requirement: Recolor effect application
The system SHALL apply a recolor effect by replacing the color of each pixel with the target color, weighted per-pixel by the normalized mask value (mask/255); fully-masked pixels take the target color fully, unmasked pixels are unchanged, and feathered pixels blend.

#### Scenario: Fully masked pixel recolored
- **WHEN** a pixel has mask value 255 under a recolor effect with color C
- **THEN** the pixel's RGB becomes C (alpha unchanged)

#### Scenario: Feathered pixel blends
- **WHEN** a pixel has mask value m (0 < m < 255) under a recolor effect with color C and original color O
- **THEN** the pixel's RGB becomes a blend: O * (1 - m/255) + C * (m/255)

### Requirement: Alpha-erase effect application
The system SHALL apply an alpha-erase effect by reducing each pixel's alpha channel by the effect amount, weighted per-pixel by the normalized mask value; fully-masked pixels are erased by the full amount, unmasked pixels keep their alpha.

#### Scenario: Fully masked full erase
- **WHEN** a pixel has mask value 255 under an alpha-erase effect with amount 1.0
- **THEN** the pixel's alpha becomes 0 (fully transparent)

#### Scenario: Partial erase by mask
- **WHEN** a pixel has mask value m (0 < m < 255) under an alpha-erase effect with amount A
- **THEN** the pixel's alpha is reduced by A * (m/255)

### Requirement: Full recompute on document change
The system SHALL recompute the composited output from scratch (base layer through all visible layers) whenever any document mutation occurs (layer add/remove/update/reorder/visibility toggle), in the MVP. No incremental caching is required for correctness in the MVP.

#### Scenario: Layer add triggers recompute
- **WHEN** a new adjustment layer is committed
- **THEN** the composited output is recomputed over the full layer stack and the display updates

### Requirement: Compositing engine reserves incremental-caching extension points
The system SHALL design the compositing engine interface so that incremental caching can be added later without changing its public contract: each adjustment layer exposes a stable cache key derived from its effect and mask, and the engine exposes a recompute-from-layer-N hook. The MVP need not implement caching, only the hooks.

#### Scenario: Layer carries a cache key
- **WHEN** the compositing engine inspects an adjustment layer
- **THEN** the layer provides a cache key that changes if and only if the layer's effect parameters or mask content change

#### Scenario: Partial recompute hook available
- **WHEN** a future optimization recomputes only affected layers
- **THEN** it can invoke the engine's recompute-from-layer-N interface without altering existing call sites
