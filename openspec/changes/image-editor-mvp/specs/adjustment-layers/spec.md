## ADDED Requirements

### Requirement: Layer-stack document model
The system SHALL represent a document as an ordered layer stack consisting of exactly one read-only base layer (the opened image) followed by zero or more adjustment layers. The document's pixel dimensions equal the base layer dimensions.

#### Scenario: New document from opened image
- **WHEN** the user opens an image
- **THEN** a new document is created with that image as the sole base layer and no adjustment layers

### Requirement: Adjustment layer structure
The system SHALL model each adjustment layer as an effect bound to a mask: the effect describes a pixel operation (recolor or alpha-erase) with its parameters, and the mask is a grayscale buffer (0..255) modulating where and how strongly the effect applies.

#### Scenario: Layer with recolor effect
- **WHEN** an adjustment layer holds a recolor effect with target color C and a mask M
- **THEN** the layer describes "replace color with C at strength proportional to M" over the masked region

#### Scenario: Layer with alpha-erase effect
- **WHEN** an adjustment layer holds an alpha-erase effect with amount A and a mask M
- **THEN** the layer describes "reduce alpha by A at strength proportional to M" over the masked region

### Requirement: Commit selection as a new adjustment layer
The system SHALL, when the user applies an operation (recolor or alpha-erase) to the current live selection, create a new adjustment layer whose mask is the current selection and whose effect is the chosen operation with its parameters.

#### Scenario: Apply recolor commits a layer
- **WHEN** the user has a live selection and applies a recolor operation with color C
- **THEN** a new adjustment layer is appended with effect recolor(C) and mask equal to the current selection, and the live selection is cleared

#### Scenario: Apply with empty selection is rejected
- **WHEN** the user attempts to apply an operation while the live selection is empty
- **THEN** the system does not create an adjustment layer and indicates that a selection is required

### Requirement: Layer management operations
The system SHALL support the following operations on adjustment layers: delete, toggle visibility (show/hide), reorder (move up/down in the stack), and mark one layer as the active layer for editing.

#### Scenario: Hide a layer
- **WHEN** the user toggles visibility off on an adjustment layer
- **THEN** that layer is excluded from compositing as if removed, until toggled back on

#### Scenario: Reorder changes stacking
- **WHEN** the user moves an adjustment layer above another
- **THEN** compositing applies the reordered layers in the new order, which may change the visible result

#### Scenario: Active layer selection
- **WHEN** the user clicks an adjustment layer in the layer panel
- **THEN** that layer becomes the active layer, to which subsequent parameter edits apply

### Requirement: Undo/redo via command stack
The system SHALL maintain an undo stack and a redo stack of document-mutation commands (AddLayer, RemoveLayer, UpdateLayer, Reorder) rather than pixel snapshots. Undo pops the most recent command and applies its inverse; redo reapplies a popped command.

#### Scenario: Undo a layer addition
- **WHEN** the user triggers undo immediately after committing a new adjustment layer
- **THEN** the added layer is removed and the document returns to its prior state

#### Scenario: Redo re-applies undone command
- **WHEN** the user triggers redo after an undo
- **THEN** the previously undone command is reapplied and the document returns to the state before the undo

#### Scenario: New edit clears redo stack
- **WHEN** the user performs a new document edit after one or more undos
- **THEN** the redo stack is cleared and the new edit becomes the top of the undo stack

#### Scenario: Tolerance/feather adjustment is undoable
- **WHEN** the user changes an effect parameter (e.g. recolor target color) on an existing layer and then undoes
- **THEN** the parameter reverts to its previous value

### Requirement: Base layer is never mutated
The system SHALL treat the base layer as read-only; all edits are expressed as adjustment layers above it, so the original image data is always recoverable by deleting or hiding all adjustment layers.

#### Scenario: Remove all adjustments restores original
- **WHEN** all adjustment layers are deleted or hidden
- **THEN** the composited output equals the original opened image exactly
