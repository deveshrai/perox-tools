# Layouts and placement

Elements in a window are either **laid out**, arranged by a layout that keeps them in order as the window resizes, or **placed freely**, each at its own position.

## Layouts

| Layout | Arranges its children |
|---|---|
| [VerticalBox](../elements/VerticalBox.md) | In a column, top to bottom |
| [HorizontalBox](../elements/HorizontalBox.md) | In a row, left to right |
| [GridBox](../elements/GridBox.md) | In rows and columns |
| [GroupBox](../elements/GroupBox.md) | One child (usually a layout) inside a titled frame |

The *Box* layouts add the style's padding and spacing, so a window looks right on each system. A layout gives each child its preferred size and shares spare room by **stretch**: a child with `horizontal-stretch: 1` takes the spare width; two with `1` share it.

In the designer, drop widgets into a layout and they take their place; drag within it to reorder. Select some elements and press **Lay out vertically**, **horizontally** or **in a grid** to put them in one.

Use layouts for most windows: they resize properly, follow the style's spacing, and keep working when text is translated into a longer language.

## Free placement

Inside a `Rectangle`, a `Window` without a layout, or a `TouchArea`, each child has an `x` and a `y` (from the parent's top left) and its own size.

- Drag to move; drag a handle to resize. Moves snap to an 8 px grid unless snapping is off.
- **Align** lines a selection up by an edge or centre; **Space evenly** spreads it out.
- **Break layout** turns a layout's children into freely placed ones, where they are.

Use free placement for pictures, overlapping elements, and drawings. A freely placed window doesn't adapt to its size by itself: bind sizes to the parent (`width: parent.width - 32px;`) where it should.

## Sizes

Every element has `width`, `height`, and minimum, maximum and preferred sizes. In a layout, set a minimum or preferred size rather than a fixed one, so the layout can still do its job. The window's `preferred-width` and `preferred-height` are its size when it opens.

## Tab order

Keyboard focus moves through widgets in the order they're written in the file. **Tab order** on the designer's toolbar numbers the widgets on the canvas; select one and use **Earlier** or **Later** in the inspector to change its place.

![Tab order shown on the canvas](../../screenshots/tab-order.png)

In a layout, the order on screen is the order in the file, so changing one moves the other. In free placement, the order can change without anything moving.

## Repeated and conditional elements

**Repeat / if**, in the inspector, turns an element into a `for` or an `if`:

```slint
export component Example inherits Window {
    in property <[string]> names: ["Ada", "Grace", "Alan"];
    in property <bool> signed_in;
    VerticalLayout {
        for name in root.names: Text { text: name; }
        if root.signed_in: Text { text: "Welcome back"; }
    }
}
```

A `for` makes one element per item of a model, and follows it as it changes; an `if` shows the element only while the condition holds.
