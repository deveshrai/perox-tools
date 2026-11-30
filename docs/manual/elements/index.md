# Element reference

Every element in the designer's palette, with a picture of it, a sample you can copy, its properties and events, and the Rust method an event becomes. The pictures are drawn by Slint from the sample on each page, in the Cupertino style; your app looks the same in its own style (see [Styles and dark mode](../guide/styles.md)).

Elements come from two places. Slint's built-in elements (`Text`, `Rectangle`, `Image`, `TouchArea`, `Path`, menus, `Timer`) need no import. The standard widgets (`Button`, `LineEdit`, the layouts with *Box* in their name, lists and tables) are imported from `std-widgets.slint`; the designer adds the import when you drop one.

Anything Slint has works in PeroxIDE, listed here or not: the designer shows an element it doesn't know with its properties as source. The [Slint reference](https://docs.slint.dev) covers every element and property.
