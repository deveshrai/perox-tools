# Components and inherited forms

## Components

A **component** is a reusable part: a card, a labelled field, a toolbar. Make it once, use it on any form, and change it in one place.

**File › New Component…** makes one in its own file. Design it like a window; then declare the properties a form using it should be able to set, with **Declare** in the inspector (or by hand):

```slint
{{#include ../../../apps/peroxide/templates/dashboard/parts/stat_card.slint}}
```

The project's components appear in the palette's **Components** section, for every form in the project. Drop one, and its declared properties appear in the inspector like a widget's.

![A project component in the palette and on a form](../../screenshots/components.png)

### Components that hold others

A component with `@children` in it takes content, like a layout: whatever is dropped on it goes there.

```slint
import { Palette } from "std-widgets.slint";

export component Panel inherits Rectangle {
    in property <string> title;
    background: Palette.alternate-background;
    border-radius: 8px;
    VerticalLayout {
        padding: 12px;
        spacing: 6px;
        Text { text: root.title; font-weight: 700; }
        @children
    }
}
```

### Libraries

Components shared between apps can live in a folder of their own. Name it in `ui/slint-project.json`, and its components appear in the palette under their library's name, imported as `@name`:

```json
{ "edition": "1.19", "main": "app.slint", "library-paths": { "widgets": "../../shared/widgets.slint" } }
```

## Inherited forms

An **inherited form** starts with everything another form has, and adds to it: an admin window that is the user window plus a few controls, say.

**File › New Inherited Form…**, then pick the form to start from. The new form shows the base's elements, greyed: they're edited in the base's file. You can set the base's properties, and add elements of your own.

![An inherited form: the base's elements greyed, with more added](../../screenshots/inherited-form.png)

Slint gives Rust only a component's own properties and callbacks, not its base's. So the new form passes the base's on under `base_` names (`base_name`, `base_save_clicked`), and its handlers trait has them all.
