package dev.perox.ui;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.Application;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.ContextThemeWrapper;
import android.widget.Toast;
import java.util.concurrent.CountDownLatch;

/**
 * perox-ui's Android side: the system's own message boxes, toasts and notifications,
 * called from Rust (crates/perox-ui/src/android_native.rs) through JNI. Compiled once to
 * dex (crates/perox-ui/java/build.sh); PeroxIDE's packager adds it to every app's APK.
 *
 * The app's Rust code runs on its own thread, not Android's UI thread: a message box is
 * shown on the UI thread while the app's thread waits for the answer.
 */
public final class Native {
    private static final String CHANNEL = "perox";
    private static final int ASK_NOTIFICATIONS = 0x7e40;

    /** The message box being answered, so leaving the app can answer it (see watch). */
    private static AlertDialog open;
    private static CountDownLatch waiting;
    /** Notifications posted before the user allowed them: shown once they do. */
    private static final java.util.ArrayList<Object[]> pending = new java.util.ArrayList<>();
    private static boolean watching;

    private Native() {}

    /**
     * Runs on Android's UI thread. Not Activity.runOnUiThread: a NativeActivity's own
     * handler can be missing (null on recent Android), the main looper never is.
     */
    private static void onUi(Runnable r) {
        new Handler(Looper.getMainLooper()).post(r);
    }

    /**
     * Shows a message box and waits (on the calling, non-UI thread) for the answer: the
     * index of the button pressed, or -1 when it was dismissed (Back, a tap outside, or
     * the app leaving the screen). buttons: one to three labels, in the order
     * [positive, negative, neutral].
     */
    public static int message(final Activity a, final String title, final String text,
                              final String[] buttons) {
        final CountDownLatch done = new CountDownLatch(1);
        final int[] answer = {-1};
        onUi(new Runnable() {
            @Override
            public void run() {
                watch(a);
                Context themed = new ContextThemeWrapper(a, android.R.style.Theme_DeviceDefault_DayNight);
                AlertDialog.Builder b = new AlertDialog.Builder(themed);
                if (title != null && !title.isEmpty()) {
                    b.setTitle(title);
                }
                b.setMessage(text);
                for (int i = 0; i < buttons.length && i < 3; i++) {
                    final int index = i;
                    DialogInterface.OnClickListener l = new DialogInterface.OnClickListener() {
                        @Override
                        public void onClick(DialogInterface d, int which) {
                            answer[0] = index;
                            done.countDown();
                        }
                    };
                    if (i == 0) {
                        b.setPositiveButton(buttons[i], l);
                    } else if (i == 1) {
                        b.setNegativeButton(buttons[i], l);
                    } else {
                        b.setNeutralButton(buttons[i], l);
                    }
                }
                b.setOnDismissListener(new DialogInterface.OnDismissListener() {
                    @Override
                    public void onDismiss(DialogInterface d) {
                        open = null;
                        waiting = null;
                        done.countDown();
                    }
                });
                open = b.show();
                waiting = done;
            }
        });
        try {
            done.await();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        return answer[0];
    }

    /** A toast: Android's own short message at the bottom of the screen. */
    public static void toast(final Activity a, final String text, final boolean longer) {
        onUi(new Runnable() {
            @Override
            public void run() {
                Toast.makeText(a.getApplicationContext(), text,
                        longer ? Toast.LENGTH_LONG : Toast.LENGTH_SHORT).show();
            }
        });
    }

    /**
     * A notification in the system's shade; tapping it brings the app back. The first
     * time, Android asks the user to allow notifications, and this one is shown if they do.
     * Returns false when the user has turned them off.
     */
    public static boolean notify(final Activity a, final int id, final String title, final String text) {
        if (Build.VERSION.SDK_INT >= 33
                && a.checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                != PackageManager.PERMISSION_GRANTED) {
            synchronized (pending) {
                pending.add(new Object[] {id, title, text});
            }
            onUi(new Runnable() {
                @Override
                public void run() {
                    watch(a);
                    a.requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"},
                            ASK_NOTIFICATIONS);
                }
            });
            return true;
        }
        return post(a, id, title, text);
    }

    private static boolean post(Activity a, int id, String title, String text) {
        NotificationManager nm = a.getSystemService(NotificationManager.class);
        if (nm == null) {
            return false;
        }
        if (nm.getNotificationChannel(CHANNEL) == null) {
            nm.createNotificationChannel(new NotificationChannel(CHANNEL, "Notifications",
                    NotificationManager.IMPORTANCE_DEFAULT));
        }
        Intent open = a.getPackageManager().getLaunchIntentForPackage(a.getPackageName());
        Notification.Builder b = new Notification.Builder(a, CHANNEL)
                .setSmallIcon(android.R.drawable.stat_notify_chat)
                .setContentTitle(title)
                .setAutoCancel(true);
        if (text != null && !text.isEmpty()) {
            b.setContentText(text);
            b.setStyle(new Notification.BigTextStyle().bigText(text));
        }
        if (open != null) {
            open.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
            b.setContentIntent(PendingIntent.getActivity(a, 0, open,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
        nm.notify(id, b.build());
        return nm.areNotificationsEnabled();
    }

    /**
     * Follows the activity's lifecycle (once). Before it pauses, a message box still open
     * is answered as dismissed: Android waits for the app's thread when it pauses, and
     * that thread is waiting for the answer. When it resumes (after the permission
     * prompt), notifications waiting for it are shown, if allowed.
     */
    private static void watch(final Activity a) {
        if (watching) {
            return;
        }
        watching = true;
        a.getApplication().registerActivityLifecycleCallbacks(new Application.ActivityLifecycleCallbacks() {
            @Override
            public void onActivityPrePaused(Activity act) {
                CountDownLatch w = waiting;
                AlertDialog d = open;
                waiting = null;
                open = null;
                if (d != null) {
                    d.setOnDismissListener(null);
                    d.dismiss();
                }
                if (w != null) {
                    w.countDown();
                }
            }

            @Override
            public void onActivityResumed(Activity act) {
                Object[][] now;
                synchronized (pending) {
                    if (pending.isEmpty()) {
                        return;
                    }
                    now = pending.toArray(new Object[0][]);
                    pending.clear();
                }
                if (act.checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                        == PackageManager.PERMISSION_GRANTED) {
                    for (Object[] n : now) {
                        post(act, (Integer) n[0], (String) n[1], (String) n[2]);
                    }
                }
            }

            @Override public void onActivityCreated(Activity act, Bundle b) {}
            @Override public void onActivityStarted(Activity act) {}
            @Override public void onActivityPaused(Activity act) {}
            @Override public void onActivityStopped(Activity act) {}
            @Override public void onActivitySaveInstanceState(Activity act, Bundle b) {}
            @Override public void onActivityDestroyed(Activity act) {}
        });
    }

    // ── Files: Downloads, opening and sharing ──

    /** The MIME type for a file name's extension, else a generic one. */
    public static String mimeOf(String name) {
        int dot = name.lastIndexOf('.');
        String ext = dot < 0 ? "" : name.substring(dot + 1).toLowerCase(java.util.Locale.ROOT);
        String m = android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
        return m != null ? m : "application/octet-stream";
    }

    /**
     * Saves data as a new file in the shared Downloads folder (MediaStore: no permission
     * needed), where the user finds it in Files and Downloads. Returns its content:// URI.
     */
    public static String saveToDownloads(Activity a, String name, byte[] data) throws java.io.IOException {
        android.content.ContentResolver r = a.getContentResolver();
        android.content.ContentValues v = new android.content.ContentValues();
        v.put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME, name);
        v.put(android.provider.MediaStore.MediaColumns.MIME_TYPE, mimeOf(name));
        v.put(android.provider.MediaStore.MediaColumns.IS_PENDING, 1);
        android.net.Uri uri = r.insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
        if (uri == null) {
            throw new java.io.IOException("Android wouldn't make " + name + " in Downloads");
        }
        try (java.io.OutputStream out = r.openOutputStream(uri)) {
            if (out == null) {
                throw new java.io.IOException("couldn't write " + name);
            }
            out.write(data);
        } catch (java.io.IOException e) {
            r.delete(uri, null, null);
            throw e;
        }
        v.clear();
        v.put(android.provider.MediaStore.MediaColumns.IS_PENDING, 0);
        r.update(uri, v, null, null);
        return uri.toString();
    }

    /**
     * A content:// URI other apps can read a file of this app's through (see Files): a
     * file in its files or cache folder. Anything else is refused.
     */
    public static String fileUri(Activity a, String path) throws java.io.IOException {
        String file = new java.io.File(path).getCanonicalPath();
        String[][] roots = {
            {"files", a.getFilesDir().getCanonicalPath()},
            {"cache", a.getCacheDir().getCanonicalPath()},
        };
        for (String[] root : roots) {
            if (file.startsWith(root[1] + "/")) {
                return new android.net.Uri.Builder().scheme("content")
                    .authority(a.getPackageName() + Files.SUFFIX)
                    .appendPath(root[0])
                    .appendEncodedPath(android.net.Uri.encode(file.substring(root[1].length() + 1), "/"))
                    .build().toString();
            }
        }
        throw new java.io.IOException(path + " isn't in the app's own folders, so other apps can't be given it");
    }

    private static String typeOf(Activity a, android.net.Uri uri, String name) {
        String t = "content".equals(uri.getScheme()) ? a.getContentResolver().getType(uri) : null;
        return t != null ? t : mimeOf(name);
    }

    /** Opens a content:// URI, or a web or mailto link, in the app the user has for it. */
    public static void view(Activity a, String target) {
        android.net.Uri uri = android.net.Uri.parse(target);
        Intent i = new Intent(Intent.ACTION_VIEW);
        if ("content".equals(uri.getScheme())) {
            i.setDataAndType(uri, typeOf(a, uri, target));
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        } else {
            i.setData(uri);
        }
        a.startActivity(Intent.createChooser(i, null));
    }

    /** Android's share sheet for a content:// URI. */
    public static void share(Activity a, String target, String title) {
        android.net.Uri uri = android.net.Uri.parse(target);
        Intent i = new Intent(Intent.ACTION_SEND);
        i.setType(typeOf(a, uri, target));
        i.putExtra(Intent.EXTRA_STREAM, uri);
        i.setClipData(android.content.ClipData.newRawUri(null, uri));
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        a.startActivity(Intent.createChooser(i, title));
    }

    /** The Downloads list (the Files app). */
    public static void showDownloads(Activity a) {
        Intent i = new Intent(android.app.DownloadManager.ACTION_VIEW_DOWNLOADS);
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        a.startActivity(i);
    }

    // ── Clipboard ──

    /** The clipboard's text, or null. Android lets an app read it only while it's in front. */
    public static String clipboardText(Activity a) {
        android.content.ClipboardManager c =
            (android.content.ClipboardManager) a.getSystemService(Context.CLIPBOARD_SERVICE);
        android.content.ClipData clip = c == null ? null : c.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0) {
            return null;
        }
        CharSequence t = clip.getItemAt(0).coerceToText(a);
        return t == null ? null : t.toString();
    }

    public static void setClipboardText(Activity a, String text) {
        android.content.ClipboardManager c =
            (android.content.ClipboardManager) a.getSystemService(Context.CLIPBOARD_SERVICE);
        if (c != null) {
            c.setPrimaryClip(android.content.ClipData.newPlainText(null, text));
        }
    }
}
