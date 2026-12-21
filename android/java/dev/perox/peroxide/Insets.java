package dev.perox.peroxide;

import android.app.Activity;
import android.view.View;
import android.view.WindowInsets;

/**
 * The strips at the top and bottom of the IDE's window that something else covers: the
 * status and navigation bars, and in a desktop window (DeX, freeform) the caption bar.
 * NativeActivity draws its surface under all of them, so the IDE leaves them empty.
 *
 * The caption bar is asked for by type: once DeX has resized a window it marks the
 * caption as consumed, and the old system-window inset reads 0 while the bar still
 * covers the window's top.
 */
public final class Insets {
    private Insets() {}

    /** {top, bottom} in pixels. */
    public static int[] get(Activity activity) {
        View decor = activity.getWindow().getDecorView();
        WindowInsets wi = decor.getRootWindowInsets();
        int top = 0;
        int bottom = 0;
        if (wi != null) {
            android.graphics.Insets bars = wi.getInsets(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            android.graphics.Insets caption =
                    wi.getInsetsIgnoringVisibility(WindowInsets.Type.captionBar());
            top = Math.max(Math.max(bars.top, caption.top), wi.getSystemWindowInsetTop());
            bottom = Math.max(bars.bottom, wi.getSystemWindowInsetBottom());
        }
        return new int[] {top, bottom};
    }

    /** What each source says, for the log. */
    public static String describe(Activity activity) {
        View decor = activity.getWindow().getDecorView();
        WindowInsets wi = decor.getRootWindowInsets();
        StringBuilder s = new StringBuilder();
        if (wi == null) {
            s.append("no root insets");
        } else {
            s.append("systemWindow=").append(wi.getSystemWindowInsetTop())
                    .append('/').append(wi.getSystemWindowInsetBottom())
                    .append(" caption=").append(wi.getInsets(WindowInsets.Type.captionBar()).top)
                    .append(" captionIgnoringVisibility=")
                    .append(wi.getInsetsIgnoringVisibility(WindowInsets.Type.captionBar()).top)
                    .append(" status=").append(wi.getInsets(WindowInsets.Type.statusBars()).top)
                    .append(" nav=").append(wi.getInsets(WindowInsets.Type.navigationBars()).bottom);
        }
        View content = decor.findViewById(android.R.id.content);
        if (content != null) {
            int[] at = new int[2];
            content.getLocationInWindow(at);
            s.append(" content@").append(at[1]).append(" h=").append(content.getHeight());
        }
        s.append(" decor h=").append(decor.getHeight());
        return s.toString();
    }
}
