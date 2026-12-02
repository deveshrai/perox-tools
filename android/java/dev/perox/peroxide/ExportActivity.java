// PeroxIDE for Android: saves a file PeroxIDE made (an APK) wherever the person
// chooses: Downloads, a cloud drive, a USB stick. Android's "save to" picker hands its
// answer only to the activity that asked, so this small one asks, copies, and closes.
// Started with the extras "path" (the file) and "name" (the suggested name).
package dev.perox.peroxide;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.widget.Toast;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;

public class ExportActivity extends Activity {
    private static final int SAVE = 1;
    private String path;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        path = getIntent().getStringExtra("path");
        if (saved != null) {
            return; // recreated while the picker is open: its answer still comes here
        }
        Intent pick = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        pick.addCategory(Intent.CATEGORY_OPENABLE);
        pick.setType(getIntent().getStringExtra("mime") != null
                ? getIntent().getStringExtra("mime")
                : "application/vnd.android.package-archive");
        pick.putExtra(Intent.EXTRA_TITLE, getIntent().getStringExtra("name"));
        startActivityForResult(pick, SAVE);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request == SAVE && result == RESULT_OK && data != null && data.getData() != null) {
            Uri to = data.getData();
            try (InputStream in = new FileInputStream(path);
                 OutputStream out = getContentResolver().openOutputStream(to, "wt")) {
                byte[] buf = new byte[1 << 16];
                for (int n; (n = in.read(buf)) > 0; ) {
                    out.write(buf, 0, n);
                }
                Toast.makeText(this, "Exported " + getIntent().getStringExtra("name"), Toast.LENGTH_SHORT).show();
            } catch (Exception e) {
                Toast.makeText(this, "Couldn't export: " + e.getMessage(), Toast.LENGTH_LONG).show();
            }
        }
        finish();
    }
}
