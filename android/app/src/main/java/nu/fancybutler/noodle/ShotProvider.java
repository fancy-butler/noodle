// Noodle on Android — where the camera app saves a photo for Noodle: a file in Noodle's cache,
// handed to the camera as a content:// address it may write once.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
package nu.fancybutler.noodle;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileNotFoundException;

public class ShotProvider extends ContentProvider {
    static final String AUTHORITY = "nu.fancybutler.noodle.shots";

    static File dir(android.content.Context c) {
        File d = new File(c.getCacheDir(), "shots");
        d.mkdirs();
        return d;
    }

    private File file(Uri u) {
        String name = u.getLastPathSegment();
        if (name == null || name.contains("/") || name.contains("..")) name = "shot.jpg";
        return new File(dir(getContext()), name);
    }

    @Override public boolean onCreate() { return true; }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        return ParcelFileDescriptor.open(file(uri), ParcelFileDescriptor.parseMode(mode));
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String sel, String[] args, String sort) {
        File f = file(uri);
        MatrixCursor c = new MatrixCursor(new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
        c.addRow(new Object[]{f.getName(), f.length()});
        return c;
    }

    static String mime(String name) {
        String n = name.toLowerCase();
        if (n.endsWith(".pdf")) return "application/pdf";
        if (n.endsWith(".png")) return "image/png";
        return "image/jpeg";
    }

    @Override public String getType(Uri uri) { String n = uri.getLastPathSegment(); return mime(n == null ? "" : n); }
    @Override public Uri insert(Uri uri, ContentValues v) { return null; }
    @Override public int delete(Uri uri, String s, String[] a) { return 0; }
    @Override public int update(Uri uri, ContentValues v, String s, String[] a) { return 0; }
}
