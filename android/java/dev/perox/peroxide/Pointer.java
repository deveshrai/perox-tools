package dev.perox.peroxide;

import android.app.Activity;
import android.view.PointerIcon;
import android.view.View;
import android.view.ViewGroup;

/**
 * The mouse pointer's shape over the IDE (an I-beam over text, arrows on a splitter, a
 * hand on a link). winit doesn't set it on Android, so the IDE asks for it here with a
 * PointerIcon type each time the shape it wants changes.
 */
public final class Pointer {
    private Pointer() {}

    public static void set(final Activity activity, final int type) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                PointerIcon icon = PointerIcon.getSystemIcon(activity, type);
                // NativeActivity's surface view sits a few views down: each one asked
                // for the icon under the pointer gives the same answer.
                apply(activity.getWindow().getDecorView(), icon);
            }
        });
    }

    private static void apply(View view, PointerIcon icon) {
        view.setPointerIcon(icon);
        if (view instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) view;
            for (int i = 0; i < group.getChildCount(); i++) {
                apply(group.getChildAt(i), icon);
            }
        }
    }
}
