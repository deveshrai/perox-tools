// perox-ui's Android side: hands an app's own files (its files and cache folders) to
// other apps, read-only, through content:// URIs (Native.fileUri), as Android requires
// for opening or sharing a file in another app. PeroxIDE's packager declares it in every
// app's manifest, as <package>.perox.files, not exported: only URIs the app grants work.
package dev.perox.ui;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.List;

public class Files extends ContentProvider {
    /** Added to the app's package name for the authority. */
    public static final String SUFFIX = ".perox.files";

    @Override
    public boolean onCreate() {
        return true;
    }

    private File file(Uri uri) throws FileNotFoundException {
        List<String> parts = uri.getPathSegments();
        if (parts.size() < 2) {
            throw new FileNotFoundException(String.valueOf(uri));
        }
        File root;
        if ("files".equals(parts.get(0))) {
            root = getContext().getFilesDir();
        } else if ("cache".equals(parts.get(0))) {
            root = getContext().getCacheDir();
        } else {
            throw new FileNotFoundException(String.valueOf(uri));
        }
        try {
            String base = root.getCanonicalPath() + "/";
            File f = new File(root, String.join("/", parts.subList(1, parts.size())));
            if (!f.getCanonicalPath().startsWith(base) || !f.isFile()) {
                throw new FileNotFoundException(f.getPath());
            }
            return f;
        } catch (IOException e) {
            throw new FileNotFoundException(e.getMessage());
        }
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        return ParcelFileDescriptor.open(file(uri), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        return Native.mimeOf(String.valueOf(uri.getLastPathSegment()));
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] args, String order) {
        try {
            File f = file(uri);
            MatrixCursor c = new MatrixCursor(new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
            c.addRow(new Object[] {f.getName(), f.length()});
            return c;
        } catch (IOException e) {
            return null;
        }
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection, String[] args) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] args) {
        return 0;
    }
}
