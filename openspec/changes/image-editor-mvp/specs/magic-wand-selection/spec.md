## ADDED Requirements

### Requirement: Flood-fill selection by color tolerance
The system SHALL select, given a seed pixel, all pixels reachable from the seed via 4-connectivity whose color is within a configurable RGB tolerance of the seed pixel's color. Tolerance is measured by the **Chebyshev distance** (the maximum of the per-channel absolute differences: `max(|ΔR|, |ΔG|, |ΔB|)`), matching Photoshop/GIMP magic-wand behavior. The selection result is a mask of the same dimensions as the document.

#### Scenario: Exact match (tolerance 0)
- **WHEN** the user clicks a pixel with tolerance set to 0
- **THEN** the system selects only the connected region of pixels whose RGB values exactly equal the seed pixel's RGB values

#### Scenario: Tolerance includes near-colors
- **WHEN** the user clicks a pixel with tolerance T > 0
- **THEN** the system selects every pixel connected to the seed (4-connectivity) whose Chebyshev distance from the seed color (max of per-channel absolute differences) is less than or equal to T

#### Scenario: Unconnected same-color region excluded
- **WHEN** two regions share the seed pixel's color but are separated by pixels outside tolerance
- **THEN** only the region connected to the seed is selected

### Requirement: Configurable tolerance
The system SHALL expose a tolerance control that the user adjusts before or after clicking; each new click uses the tolerance value current at click time.

#### Scenario: Lower tolerance yields smaller selection
- **WHEN** the user clicks the same seed pixel with a lower tolerance value than a previous click
- **THEN** the resulting selection is a subset of (or equal to) the higher-tolerance selection for that seed

### Requirement: Default feather on selection edges
The system SHALL apply a default 1–2px Gaussian feather to the boundary of every newly produced flood-fill mask, producing soft (0..255) mask values at edges rather than hard 0/1 boundaries.

#### Scenario: Feathered edge values
- **WHEN** a flood-fill produces a binary region
- **THEN** the mask values along the region boundary transition through intermediate values (e.g. 64, 128, 191) over ~1–2 pixels instead of jumping directly from 0 to 255

### Requirement: Add selection mode
The system SHALL support an "add to selection" mode (activated by holding Shift while clicking) in which the new flood-fill mask is unioned with the current selection.

#### Scenario: Shift-click unions selections
- **WHEN** the user Shift-clicks a second seed pixel
- **THEN** the new flood-fill mask is combined with the existing selection via union (per-pixel maximum) and the unioned region becomes the current selection

### Requirement: Subtract selection mode
The system SHALL support a "subtract from selection" mode (activated by holding Alt while clicking) in which the new flood-fill mask is subtracted from the current selection.

#### Scenario: Alt-click subtracts from selection
- **WHEN** the user Alt-clicks a seed pixel
- **THEN** the new flood-fill mask is subtracted from the existing selection (per-pixel: result = current * (1 - new/255)) and the reduced region becomes the current selection

### Requirement: Live selection is a grayscale mask
The system SHALL represent the current (uncommitted) selection as a grayscale mask buffer (0 = not selected, 255 = fully selected, intermediate = feathered) of the same dimensions as the document, which can be combined via add/subtract modes and committed to an adjustment layer.

#### Scenario: Fresh selection replaces previous
- **WHEN** the user clicks a seed pixel without Shift or Alt while a selection already exists
- **THEN** the previous selection is replaced entirely by the new flood-fill mask

### Requirement: Marching-ants visualization
The system SHALL render an animated marching-ants outline over the live selection on an overlay above the canvas, so the user can see which pixels are currently selected.

#### Scenario: Selection visible as animated outline
- **WHEN** a non-empty live selection exists
- **THEN** the overlay canvas displays an animated dashed outline tracing the boundary of the selected region

#### Scenario: Empty selection has no outline
- **WHEN** the live selection is empty (no pixels selected)
- **THEN** the overlay canvas displays no selection outline
