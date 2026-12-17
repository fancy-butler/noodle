// Noodle on Android — the Java half. Noodle itself is native (Rust, in libnoodle_android.so,
// run by NativeActivity); this class adds what only Java can reach:
//   - MIDI keyboards (USB or Bluetooth) through android.media.midi, every device's output
//     ports opened and their bytes passed to the native side;
//   - the system document picker, whose chosen files are copied into the app's cache so the
//     native side can read them as plain files.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
package nu.fancybutler.noodle;

import android.app.NativeActivity;
import android.content.Intent;
import android.database.Cursor;
import android.media.midi.MidiDevice;
import android.media.midi.MidiDeviceInfo;
import android.media.midi.MidiManager;
import android.media.midi.MidiOutputPort;
import android.media.midi.MidiReceiver;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.OpenableColumns;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

public class MainActivity extends NativeActivity {
    static {
        // load it ourselves too, so the native methods below resolve
        System.loadLibrary("noodle_android");
    }

    static native void nativePicked(int id, String[] paths);
    static native void nativeMidi(byte[] data);
    static native void nativeMidiDevices(String[] names);

    private MidiManager midi;
    private final Map<Integer, MidiDevice> open = new HashMap<>();
    private final Map<Integer, String> names = new HashMap<>();
    private final Handler main = new Handler(Looper.getMainLooper());

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        fullScreen();
        startMidi();
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) fullScreen();
    }

    private void fullScreen() {
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = getWindow().getInsetsController();
            if (c != null) {
                c.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        }
    }

    // ---- MIDI keyboards -------------------------------------------------------------------

    private void startMidi() {
        if (!getPackageManager().hasSystemFeature("android.software.midi")) return;
        midi = (MidiManager) getSystemService(MIDI_SERVICE);
        if (midi == null) return;
        for (MidiDeviceInfo info : midi.getDevices()) openDevice(info);
        midi.registerDeviceCallback(new MidiManager.DeviceCallback() {
            @Override public void onDeviceAdded(MidiDeviceInfo info) { openDevice(info); }
            @Override public void onDeviceRemoved(MidiDeviceInfo info) {
                MidiDevice d = open.remove(info.getId());
                names.remove(info.getId());
                if (d != null) try { d.close(); } catch (Exception ignored) {}
                report();
            }
        }, main);
    }

    private void openDevice(final MidiDeviceInfo info) {
        if (info.getOutputPortCount() == 0 || open.containsKey(info.getId())) return;
        midi.openDevice(info, device -> {
            if (device == null) return;
            open.put(info.getId(), device);
            String n = info.getProperties().getString(MidiDeviceInfo.PROPERTY_NAME);
            names.put(info.getId(), n == null ? "MIDI keyboard" : n);
            for (int p = 0; p < info.getOutputPortCount(); p++) {
                MidiOutputPort port = device.openOutputPort(p);
                if (port == null) continue;
                port.connect(new MidiReceiver() {
                    @Override public void onSend(byte[] msg, int offset, int count, long timestamp) {
                        nativeMidi(Arrays.copyOfRange(msg, offset, offset + count));
                    }
                });
            }
            report();
        }, main);
    }

    private void report() {
        nativeMidiDevices(names.values().toArray(new String[0]));
    }

    /** Called from the native side: open a link in the browser (pages, and APK updates). */
    public void openUrl(final String url) {
        main.post(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
            } catch (Exception ignored) {}
        });
    }

    // ---- choosing files ---------------------------------------------------------------------

    /** Called from the native side: open the document picker for request `id`. */
    public void openPicker(final int id, final String[] mimes, final boolean many) {
        main.post(() -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("*/*");
            boolean any = false;
            for (String m : mimes) if (m.equals("*/*")) any = true;
            if (!any && mimes.length > 0) i.putExtra(Intent.EXTRA_MIME_TYPES, mimes);
            i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, many);
            try {
                startActivityForResult(i, 4000 + id);
            } catch (Exception e) {
                nativePicked(id, new String[0]);
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request < 4000 || request > 4100) return;
        final int id = request - 4000;
        final List<Uri> uris = new ArrayList<>();
        if (result == RESULT_OK && data != null) {
            if (data.getClipData() != null) {
                for (int k = 0; k < data.getClipData().getItemCount(); k++) uris.add(data.getClipData().getItemAt(k).getUri());
            } else if (data.getData() != null) {
                uris.add(data.getData());
            }
        }
        // copying can take a moment (a big PDF): off the main thread
        new Thread(() -> {
            List<String> paths = new ArrayList<>();
            File dir = new File(getCacheDir(), "picked");
            dir.mkdirs();
            for (Uri u : uris) {
                String name = displayName(u);
                File f = new File(dir, name);
                try (InputStream in = getContentResolver().openInputStream(u); OutputStream out = new FileOutputStream(f)) {
                    byte[] buf = new byte[65536];
                    int n;
                    while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                    paths.add(f.getAbsolutePath());
                } catch (Exception ignored) {}
            }
            nativePicked(id, paths.toArray(new String[0]));
        }).start();
    }

    private String displayName(Uri u) {
        try (Cursor c = getContentResolver().query(u, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                String n = c.getString(0);
                if (n != null && !n.isEmpty()) return n.replace('/', '_');
            }
        } catch (Exception ignored) {}
        return "file-" + System.currentTimeMillis();
    }
}
