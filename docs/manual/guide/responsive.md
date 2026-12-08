# Responsive apps

A responsive app changes its layout with the window's width, not just its size: a sidebar on a desktop becomes a tab bar on a phone, a list beside its details becomes one page at a time, cards side by side wrap onto more lines. You design both layouts in the same form.

To see one, make an app from the **Responsive App** [template](../start/templates.md).

## Two sizes: wide and compact

A form is responsive when its window knows when it's narrow:

```slint
out property <bool> compact: self.width < 720px;
```

In the [designer](../ide/designer.md), the **Make responsive** button (a faded phone, in the toolbar) adds this line. After that, the toolbar has two buttons:

- **Wide** (a monitor) shows the form as on a desktop. Values set here are for every size.
- **Compact** (a phone) shows it 390 px wide, as on a phone. A value changed here is for the compact size only, and a phone icon marks it in the inspector. Its reset button goes back to the wide value.

The designer writes a value that differs by size as a choice, which you can also type yourself:

```slint
padding: root.compact ? 12px : 24px;
padding-left: (root.compact ? 12px : 24px) + root.safe-area-insets.left;
```

Forms already written this way work as they are: the designer reads these values as one per size.

## Shown at one size only

Select an element, and under **Repeat / if** in the inspector, **Show at** picks *All sizes*, *Wide only* or *Compact only*. It writes `if !root.compact :` or `if root.compact :` before the element.

## Ready-made pieces

The palette's **Responsive** section has two:

| Piece | Wide | Compact |
|---|---|---|
| **AdaptiveNav** | A sidebar with the pages | A tab bar at the bottom (up to five pages), or a menu button that opens the list over the page |
| **ListAndDetails** | A list beside its details | The list, or the details with a Back button |

**AdaptiveNav** is a [component](components.md): dropping it adds `parts/adaptive_nav.slint` to the project (yours to change; it isn't written over) and a page per name. Each page is shown for its number:

```slint
nav := AdaptiveNav {
    pages: ["Notes", "Overview", "Settings"];
    compact: root.compact;
    inset-top: root.safe-area-insets.top;
    inset-bottom: root.safe-area-insets.bottom;
    if nav.current == 0 : notes := VerticalLayout { }
    if nav.current == 1 : overview := VerticalLayout { }
    if nav.current == 2 : settings := VerticalLayout { }
}
```

Its `icons` property takes a picture per page, and `page-changed(index)` tells the code when another page is picked.

**ListAndDetails** is written into the form as ordinary elements, shown by size, with a `show-details` property that says which one a compact window shows. (A component can take only one set of elements to show, and this needs two.) Set `show-details` to `true` when something in the list is picked; Back sets it to `false`.

## Wrapping

A [FlexboxLayout](https://docs.slint.dev/latest/docs/slint/reference/layouts/flexboxlayout/) puts its items side by side while they fit, then onto the next line: cards on a dashboard, buttons in a toolbar. `flex-direction` sets the way they flow, and each item's `layout-order` can move it.

## From an agent

The same is there through [MCP](../automation/mcp.md): `designer.size` switches the designer between wide and compact, `designer.set_property` takes a `size`, and `designer.add_widget` adds `AdaptiveNav` and `ListAndDetails`.
