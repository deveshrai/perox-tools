# Menus, actions and toolbars

## A menu bar

Select the window and press **Add menu bar** in the component tray under the canvas. The menu bar appears at the top of the window (on macOS, in the system's menu bar when the app runs), and its menus in the object tree.

- **Add menu** adds a menu to the bar; **Add item**, **Add submenu** and **Add separator** fill a menu.
- Select an item to set its **title**, its **shortcut** (press **Press a shortcut…**, then the keys), and whether it's **enabled** or **checkable**.
- Double-click an item, or use the arrow beside its `activated` event, to write its handler.

![The menu bar editor](../../screenshots/menus.png)

```slint
{{#include ../elements/MenuBar.slint}}
```

Shortcuts work only on menu bar items, and Slint shows them in the system's way (⌘N on macOS, Ctrl+N elsewhere; write `Control` in `.slint` for both).

## Context menus

Drop a **ContextMenuArea** around the elements it's for, then add its menu. Right-clicking (or a long press, on a touch screen) opens it.

```slint
{{#include ../elements/ContextMenuArea.slint}}
```

## Actions

An **action** is one command used from several places: the menu item, the toolbar button and the shortcut for Save all run the same handler, and all grey out together when there's nothing to save.

Select the window: the inspector's **Actions** section lists its actions. **New action** makes one, with a name (`save`) and, if you tick **can be disabled**, an enabled flag. Then, on a menu item or a button, choose the action under **Action**.

![Actions shared by menu items and buttons](../../screenshots/actions.png)

An action is two plain declarations, and every element using it calls the one and follows the other:

```slint
callback save();                              // what it does: a Rust handler
in-out property <bool> save_enabled: true;    // whether it can run now
```

In Rust, handle `save` once, and set `ui.set_save_enabled(false)` when there's nothing to save: every menu item and button for it greys out.

## Toolbars

The palette's **ToolBar** is a `HorizontalBox` set up as a toolbar: put it at the top of the window's layout, and fill it with buttons. Give each button an [action](#actions), or wire its `clicked`.

```slint
{{#include ../elements/ToolBar.slint}}
```

The [Document Editor template](../start/templates.md) has a menu bar with File and Edit menus and their shortcuts.
