// Noodle on Android — the Java half. Noodle itself is native (Rust, in libnoodle_android.so,
// run by NativeActivity); this class adds what only Java can reach:
//   - MIDI keyboards and pads (USB or Bluetooth) through android.media.midi: every device's
//     output ports opened and their bytes passed to the native side, and its input ports kept
//     so Noodle can play it (MIDI out);
//   - Bluetooth MIDI: scanning for the MIDI service, connecting, and reconnecting next time
//     (Android only lists a Bluetooth MIDI device once an app has connected it);
//   - the system document picker, whose chosen files are copied into the app's cache so the
//     native side can read them as plain files.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
package nu.fancybutler.noodle;

import android.Manifest;
import android.app.NativeActivity;
import android.bluetooth.BluetoothAdapter;
import android.bluetooth.BluetoothDevice;
import android.bluetooth.BluetoothManager;
import android.bluetooth.le.BluetoothLeScanner;
import android.bluetooth.le.ScanCallback;
import android.bluetooth.le.ScanFilter;
import android.bluetooth.le.ScanResult;
import android.bluetooth.le.ScanSettings;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.ParcelUuid;
import android.media.midi.MidiInputPort;
import android.content.Intent;
import android.content.IntentSender;
import com.google.mlkit.vision.documentscanner.GmsDocumentScannerOptions;
import com.google.mlkit.vision.documentscanner.GmsDocumentScanning;
import com.google.mlkit.vision.documentscanner.GmsDocumentScanningResult;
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
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Set;
import java.util.UUID;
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
    static native void nativeMidiOuts(String[] names);
    static native void nativeNote(String text);
    static native void nativeLog(String text);

    /** A line for Android's log and Noodle's own. */
    static void say(String s) {
        android.util.Log.i("noodle", s);
        try { nativeLog(s); } catch (Throwable ignored) {}
    }
    static native void nativeBle(String[] names, String[] addrs, String status);

    private MidiManager midi;
    private final Map<Integer, MidiDevice> open = new HashMap<>();
    // devices that play Noodle (they have output ports), and devices Noodle can play
    private final Map<Integer, String> names = new HashMap<>();
    private final Map<Integer, String> outNames = new HashMap<>();
    private final Map<Integer, List<MidiInputPort>> inPorts = new HashMap<>();
    private final Set<Integer> opening = new HashSet<>();
    private final Handler main = new Handler(Looper.getMainLooper());

    /** A short message for the person, shown in Noodle. */
    private void note(String s) {
        try { nativeNote(s); } catch (Throwable ignored) {}
    }

    /** Called from the native side: hand some text to another app (email, messages, notes…). */
    public void shareText(final String text) {
        main.post(() -> {
            Intent i = new Intent(Intent.ACTION_SEND);
            i.setType("text/plain");
            i.putExtra(Intent.EXTRA_SUBJECT, "Noodle crash report");
            i.putExtra(Intent.EXTRA_TEXT, text);
            try { startActivity(Intent.createChooser(i, "Send the crash report")); } catch (Exception ignored) {}
        });
    }

    /** Called from the native side: hand a file (the Page as a PDF…) to another app — save to
     *  Files or Drive, print, send. It's copied into the shots folder and shared from there. */
    public void shareFile(final String path) {
        main.post(() -> {
            try {
                File src = new File(path);
                File dst = new File(ShotProvider.dir(this), src.getName());
                try (java.io.FileInputStream in = new java.io.FileInputStream(src); java.io.FileOutputStream out = new java.io.FileOutputStream(dst)) {
                    byte[] b = new byte[65536];
                    int n;
                    while ((n = in.read(b)) > 0) out.write(b, 0, n);
                }
                android.net.Uri u = android.net.Uri.parse("content://" + ShotProvider.AUTHORITY + "/" + android.net.Uri.encode(dst.getName()));
                Intent i = new Intent(Intent.ACTION_SEND);
                i.setType(ShotProvider.mime(dst.getName()));
                i.putExtra(Intent.EXTRA_STREAM, u);
                i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                startActivity(Intent.createChooser(i, "Save or send the page"));
            } catch (Exception e) {
                note("Couldn't share the page: " + e.getMessage());
            }
        });
    }

    /** A crash on the Java side is written down for the next start to show (as Rust panics are). */
    private void keepCrashes() {
        final Thread.UncaughtExceptionHandler prev = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((th, ex) -> {
            try {
                File d = new File(getFilesDir(), "noodle");
                d.mkdirs();
                java.io.StringWriter sw = new java.io.StringWriter();
                ex.printStackTrace(new java.io.PrintWriter(sw));
                java.io.FileWriter w = new java.io.FileWriter(new File(d, "last-crash.txt"));
                w.write("Noodle (Android side) · thread " + th.getName() + "\n" + sw);
                w.close();
            } catch (Exception ignored) {}
            if (prev != null) prev.uncaughtException(th, ex);
        });
    }

    @Override
    protected void onCreate(Bundle saved) {
        keepCrashes();
        super.onCreate(saved);
        fullScreen();
        startMidi();
        takeShared(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        takeShared(intent);
    }

    /** The reader's delivery number for a page to read (pick::Kind::Camera on the native side). */
    private static final int PAGE_TO_READ = 4;

    /** A page of music shared to Noodle or opened with it (a photo or a PDF): copied in and handed
     *  to the page reader, as if the camera had just taken it. */
    private void takeShared(Intent intent) {
        if (intent == null || intent.getAction() == null) return;
        final List<Uri> uris = new ArrayList<>();
        try {
            switch (intent.getAction()) {
                case Intent.ACTION_SEND: {
                    Uri u = intent.getParcelableExtra(Intent.EXTRA_STREAM);
                    if (u != null) uris.add(u);
                    break;
                }
                case Intent.ACTION_SEND_MULTIPLE: {
                    ArrayList<Uri> l = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
                    if (l != null) uris.addAll(l);
                    break;
                }
                case Intent.ACTION_VIEW:
                    if (intent.getData() != null) uris.add(intent.getData());
                    break;
                default:
                    return;
            }
        } catch (Exception e) {
            say("share: couldn't read what was shared: " + e);
        }
        // (handled once: not again when the screen turns)
        setIntent(new Intent());
        if (uris.isEmpty()) return;
        say("share: " + uris.size() + " file(s) to read");
        new Thread(() -> {
            List<String> paths = new ArrayList<>();
            File dir = new File(getCacheDir(), "shared");
            dir.mkdirs();
            for (Uri u : uris) {
                String name = displayName(u);
                // (a name without its kind on the end gets one, from what the sharing app says it is)
                String mime = intent.getType() != null ? intent.getType() : getContentResolver().getType(u);
                if (!name.contains(".")) name += "application/pdf".equals(mime) ? ".pdf" : ".jpg";
                File f = new File(dir, name);
                try (InputStream in = getContentResolver().openInputStream(u); OutputStream out = new FileOutputStream(f)) {
                    byte[] buf = new byte[65536];
                    int n;
                    while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                    String low = name.toLowerCase();
                    // (a photo shrunk here, where Android decodes it cheaply; a PDF as it is)
                    paths.add((low.endsWith(".pdf") ? f : shrink(f, 2400)).getAbsolutePath());
                } catch (Exception e) {
                    say("share: couldn't copy " + u + ": " + e);
                }
            }
            // (the reader takes one page at a time: the first)
            if (!paths.isEmpty()) nativePicked(PAGE_TO_READ, new String[]{paths.get(0)});
        }).start();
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
                forget(info.getId());
            }
        }, main);
        reconnectBluetooth();
    }

    private void forget(int id) {
        MidiDevice d = open.remove(id);
        names.remove(id);
        synchronized (inPorts) {
            outNames.remove(id);
            List<MidiInputPort> ports = inPorts.remove(id);
            if (ports != null) for (MidiInputPort p : ports) try { p.close(); } catch (Exception ignored) {}
        }
        if (d != null) try { d.close(); } catch (Exception ignored) {}
        report();
    }

    private void openDevice(final MidiDeviceInfo info) {
        if (info.getOutputPortCount() == 0 && info.getInputPortCount() == 0) return;
        if (open.containsKey(info.getId()) || opening.contains(info.getId())) return;
        opening.add(info.getId());
        midi.openDevice(info, device -> {
            opening.remove(info.getId());
            if (device != null) attach(device);
        }, main);
    }

    /** A device is open (USB, or a Bluetooth one we just connected): listen to it and keep its inputs. */
    private void attach(MidiDevice device) {
        MidiDeviceInfo info = device.getInfo();
        int id = info.getId();
        if (open.containsKey(id)) {
            try { device.close(); } catch (Exception ignored) {}
            return;
        }
        open.put(id, device);
        String n = info.getProperties().getString(MidiDeviceInfo.PROPERTY_NAME);
        if (n == null) {
            BluetoothDevice bt = info.getProperties().getParcelable(MidiDeviceInfo.PROPERTY_BLUETOOTH_DEVICE);
            n = bt != null ? btName(bt) : "MIDI device";
        }
        if (info.getOutputPortCount() > 0) names.put(id, n);
        for (int p = 0; p < info.getOutputPortCount(); p++) {
            MidiOutputPort port = device.openOutputPort(p);
            if (port == null) continue;
            port.connect(new MidiReceiver() {
                @Override public void onSend(byte[] msg, int offset, int count, long timestamp) {
                    nativeMidi(Arrays.copyOfRange(msg, offset, offset + count));
                }
            });
        }
        List<MidiInputPort> ins = new ArrayList<>();
        for (int p = 0; p < info.getInputPortCount(); p++) {
            MidiInputPort port = device.openInputPort(p);
            if (port != null) ins.add(port);
        }
        if (!ins.isEmpty()) synchronized (inPorts) {
            inPorts.put(id, ins);
            outNames.put(id, n);
        }
        report();
    }

    private void report() {
        nativeMidiDevices(names.values().toArray(new String[0]));
        synchronized (inPorts) {
            nativeMidiOuts(outNames.values().toArray(new String[0]));
        }
    }

    /** Called from the native side (its MIDI-out thread): play the device called `name`. */
    public void midiSend(String name, byte[] data) {
        synchronized (inPorts) {
            for (Map.Entry<Integer, String> e : outNames.entrySet()) {
                if (!e.getValue().equals(name)) continue;
                List<MidiInputPort> ports = inPorts.get(e.getKey());
                if (ports == null) continue;
                for (MidiInputPort p : ports) try { p.send(data, 0, data.length); } catch (Exception ignored) {}
            }
        }
    }

    // ---- the microphone (tuner, sing-it-back, mic game) --------------------------------------

    /** Called from the native side: may Noodle use the mic? If not yet, ask (the answer comes later). */
    public boolean micAllowed() {
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) return true;
        main.post(() -> requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, 78));
        return false;
    }

    // ---- the battery (shown in phone mode's header) -------------------------------------------

    /** Called from the native side: the battery's charge in percent, plus 1000 while charging;
     *  -1 if there's no battery to speak of. */
    public int battery() {
        try {
            android.os.BatteryManager bm = (android.os.BatteryManager) getSystemService(BATTERY_SERVICE);
            if (bm == null) return -1;
            int pct = bm.getIntProperty(android.os.BatteryManager.BATTERY_PROPERTY_CAPACITY);
            if (pct < 0 || pct > 100) return -1;
            return pct + (bm.isCharging() ? 1000 : 0);
        } catch (Exception e) {
            return -1;
        }
    }

    // ---- Bluetooth MIDI ---------------------------------------------------------------------

    private static final ParcelUuid MIDI_SERVICE_UUID = new ParcelUuid(UUID.fromString("03B80E5A-EDE8-4B33-A751-6CE34EC4C700"));
    private final Map<String, String> found = new LinkedHashMap<>();
    private BluetoothLeScanner scanner;
    private ScanCallback scanCb;
    private boolean scanAfterAsk;

    private SharedPreferences prefs() { return getSharedPreferences("noodle", MODE_PRIVATE); }

    private boolean btAllowed() {
        if (android.os.Build.VERSION.SDK_INT >= 31) {
            return checkSelfPermission(Manifest.permission.BLUETOOTH_SCAN) == PackageManager.PERMISSION_GRANTED
                && checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) == PackageManager.PERMISSION_GRANTED;
        }
        return checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED;
    }

    private BluetoothAdapter adapter() {
        BluetoothManager m = (BluetoothManager) getSystemService(BLUETOOTH_SERVICE);
        return m == null ? null : m.getAdapter();
    }

    private String btName(BluetoothDevice d) {
        try {
            String n = d.getName();
            if (n != null && !n.isEmpty()) return n;
        } catch (SecurityException ignored) {}
        return "Bluetooth MIDI";
    }

    private void bleStatus(String s) {
        String[] n = found.values().toArray(new String[0]);
        String[] a = found.keySet().toArray(new String[0]);
        nativeBle(n, a, s);
    }

    /** Called from the native side: look for Bluetooth MIDI devices for a few seconds. */
    public void bleScan() {
        main.post(() -> {
            if (!btAllowed()) {
                scanAfterAsk = true;
                if (android.os.Build.VERSION.SDK_INT >= 31) {
                    requestPermissions(new String[]{Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_CONNECT}, 77);
                } else {
                    requestPermissions(new String[]{Manifest.permission.ACCESS_FINE_LOCATION}, 77);
                }
                bleStatus("Allow Noodle to find nearby devices…");
                return;
            }
            startScan();
        });
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] perms, int[] results) {
        super.onRequestPermissionsResult(request, perms, results);
        if (request != 77) return;
        if (btAllowed()) {
            if (scanAfterAsk) startScan();
            reconnectBluetooth();
        } else {
            bleStatus("Noodle needs the Nearby devices permission to find Bluetooth MIDI");
        }
        scanAfterAsk = false;
    }

    private void startScan() {
        BluetoothAdapter a = adapter();
        if (a == null) { bleStatus("This phone has no Bluetooth"); return; }
        if (!a.isEnabled()) {
            bleStatus("Bluetooth is off. Turn it on and look again.");
            try { startActivity(new Intent(BluetoothAdapter.ACTION_REQUEST_ENABLE)); } catch (Exception ignored) {}
            return;
        }
        scanner = a.getBluetoothLeScanner();
        if (scanner == null) { bleStatus("Bluetooth isn't ready yet. Try again."); return; }
        stopScan();
        found.clear();
        scanCb = new ScanCallback() {
            @Override public void onScanResult(int type, ScanResult r) {
                BluetoothDevice d = r.getDevice();
                String addr = d.getAddress();
                String n = btName(d);
                if (r.getScanRecord() != null && r.getScanRecord().getDeviceName() != null) n = r.getScanRecord().getDeviceName();
                if (!n.equals(found.get(addr))) {
                    found.put(addr, n);
                    bleStatus("Looking…");
                }
            }
            @Override public void onScanFailed(int code) { bleStatus("Couldn't look for Bluetooth devices (error " + code + ")"); }
        };
        List<ScanFilter> f = new ArrayList<>();
        f.add(new ScanFilter.Builder().setServiceUuid(MIDI_SERVICE_UUID).build());
        ScanSettings s = new ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build();
        try {
            scanner.startScan(f, s, scanCb);
        } catch (SecurityException e) {
            bleStatus("Noodle needs the Nearby devices permission to find Bluetooth MIDI");
            return;
        }
        bleStatus("Looking… (switch the pads on, and Bluetooth mode on if they have one)");
        main.postDelayed(() -> {
            if (scanCb == null) return;
            stopScan();
            bleStatus(found.isEmpty() ? "Nothing found. Is it on, and not connected to another phone?" : "");
        }, 12000);
    }

    private void stopScan() {
        if (scanner != null && scanCb != null) try { scanner.stopScan(scanCb); } catch (Exception ignored) {}
        scanCb = null;
    }

    /** Called from the native side: connect the Bluetooth MIDI device at `addr`, and remember it. */
    public void bleConnect(final String addr) {
        main.post(() -> {
            stopScan();
            Set<String> saved = new HashSet<>(prefs().getStringSet("ble", new HashSet<>()));
            saved.add(addr);
            prefs().edit().putStringSet("ble", saved).apply();
            String n = found.containsKey(addr) ? found.get(addr) : addr;
            bleStatus("Connecting to " + n + "…");
            connectBt(addr, n, false);
        });
    }

    /** Called from the native side: stop reconnecting to a Bluetooth device, and let it go. */
    public void bleForget(final String name) {
        main.post(() -> {
            Set<String> saved = new HashSet<>(prefs().getStringSet("ble", new HashSet<>()));
            for (Map.Entry<Integer, MidiDevice> e : new HashMap<>(open).entrySet()) {
                MidiDeviceInfo info = e.getValue().getInfo();
                if (info.getType() != MidiDeviceInfo.TYPE_BLUETOOTH) continue;
                String n = names.containsKey(e.getKey()) ? names.get(e.getKey()) : outNames.get(e.getKey());
                if (!name.equals(n)) continue;
                BluetoothDevice bt = info.getProperties().getParcelable(MidiDeviceInfo.PROPERTY_BLUETOOTH_DEVICE);
                if (bt != null) saved.remove(bt.getAddress());
                forget(e.getKey());
            }
            prefs().edit().putStringSet("ble", saved).apply();
        });
    }

    private void connectBt(final String addr, final String n, final boolean quiet) {
        BluetoothAdapter a = adapter();
        if (a == null || midi == null || !btAllowed()) return;
        try {
            BluetoothDevice d = a.getRemoteDevice(addr);
            midi.openBluetoothDevice(d, device -> {
                if (device == null) {
                    if (!quiet) bleStatus("Couldn't connect to " + n + ". Is it on and nearby?");
                    return;
                }
                attach(device);
                int id = device.getInfo().getId();
                String got = names.containsKey(id) ? names.get(id) : (outNames.containsKey(id) ? outNames.get(id) : n);
                bleStatus("Connected: " + got);
            }, main);
        } catch (Exception e) {
            if (!quiet) bleStatus("Couldn't connect to " + n);
        }
    }

    /** Bluetooth devices connected before come back by themselves when Noodle opens. */
    private void reconnectBluetooth() {
        if (!btAllowed()) return;
        BluetoothAdapter a = adapter();
        if (a == null || !a.isEnabled()) return;
        for (String addr : prefs().getStringSet("ble", new HashSet<>())) connectBt(addr, addr, true);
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

    /** A photo no bigger than `max` pixels on its long side, the right way up (as its EXIF
     *  says), as a JPEG next to it. The original if it's already small or can't be read. */
    private File shrink(File f, int max) {
        try {
            android.graphics.BitmapFactory.Options o = new android.graphics.BitmapFactory.Options();
            o.inJustDecodeBounds = true;
            android.graphics.BitmapFactory.decodeFile(f.getAbsolutePath(), o);
            int big = Math.max(o.outWidth, o.outHeight);
            int rot = 0;
            try {
                android.media.ExifInterface ex = new android.media.ExifInterface(f.getAbsolutePath());
                switch (ex.getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, 1)) {
                    case 6: rot = 90; break;
                    case 3: rot = 180; break;
                    case 8: rot = 270; break;
                }
            } catch (Exception ignored) {}
            if (big <= 0 || (big <= max && rot == 0)) return f;
            int sample = 1;
            while (big / (sample * 2) >= max) sample *= 2;
            android.graphics.BitmapFactory.Options d = new android.graphics.BitmapFactory.Options();
            d.inSampleSize = sample;
            android.graphics.Bitmap b = android.graphics.BitmapFactory.decodeFile(f.getAbsolutePath(), d);
            if (b == null) return f;
            float k = Math.min(1f, (float) max / Math.max(b.getWidth(), b.getHeight()));
            android.graphics.Matrix m = new android.graphics.Matrix();
            m.postScale(k, k);
            m.postRotate(rot);
            android.graphics.Bitmap r = android.graphics.Bitmap.createBitmap(b, 0, 0, b.getWidth(), b.getHeight(), m, true);
            File out = new File(f.getParentFile(), f.getName().replaceAll("\\.[^.]*$", "") + "-small.jpg");
            try (FileOutputStream s = new FileOutputStream(out)) {
                r.compress(android.graphics.Bitmap.CompressFormat.JPEG, 92, s);
            }
            if (r != b) r.recycle();
            b.recycle();
            return out;
        } catch (Throwable e) {
            android.util.Log.w("noodle", "shrink: " + e);
            return f;
        }
    }

    // ---- the camera ---------------------------------------------------------------------------

    private File shot;
    private int shotId = -1;

    /** Called from the native side: take a photo for request `id` (a page of music to read). */
    public void openCamera(final int id) {
        say("camera: asked for (request " + id + ")");
        main.post(() -> {
            if (!openScanner(id)) plainCamera(id);
        });
    }

    /** Called from the native side: Noodle's own scanner (the camera, then Noodle's corner
     *  screen), skipping Google's even where it's there. */
    public void openOwnCamera(final int id) {
        say("camera: Noodle's own scanner (request " + id + ")");
        plainCamera(id);
    }

    /** Google's document scanner, where the phone has Google Play services: its own viewfinder
     *  finds the page, captures when it's steady, flattens and cleans it. False if it can't start
     *  (then the plain camera); a failure after starting falls back too. */
    private boolean openScanner(final int id) {
        try {
            getPackageManager().getPackageInfo("com.google.android.gms", 0);
        } catch (Exception e) {
            say("scanner: no Google Play services, using the camera");
            return false;
        }
        try {
            GmsDocumentScannerOptions options = new GmsDocumentScannerOptions.Builder()
                .setGalleryImportAllowed(true)
                .setPageLimit(6)
                .setResultFormats(GmsDocumentScannerOptions.RESULT_FORMAT_JPEG, GmsDocumentScannerOptions.RESULT_FORMAT_PDF)
                .setScannerMode(GmsDocumentScannerOptions.SCANNER_MODE_FULL)
                .build();
            GmsDocumentScanning.getClient(options).getStartScanIntent(this)
                .addOnSuccessListener(sender -> {
                    try {
                        prefs().edit().putInt("scanId", id).apply();
                        startIntentSenderForResult(sender, 5100, null, 0, 0, 0);
                        say("scanner: opened");
                    } catch (IntentSender.SendIntentException e) {
                        say("scanner: couldn't open: " + e);
                        plainCamera(id);
                    }
                })
                .addOnFailureListener(e -> {
                    say("scanner: unavailable (" + e + "), using the camera");
                    plainCamera(id);
                });
            return true;
        } catch (Throwable e) {
            say("scanner: couldn't start: " + e);
            return false;
        }
    }

    /** The phone's own camera app: a photo, then Noodle's corner screen. */
    private void plainCamera(final int id) {
        main.post(() -> {
            try {
                String name = "page-" + System.currentTimeMillis() + ".jpg";
                shot = new File(ShotProvider.dir(this), name);
                shotId = id;
                // Android may close Noodle while the camera is open (it needs the memory): remember
                // where the photo goes, so the next Noodle picks it up
                prefs().edit().putString("shot", shot.getAbsolutePath()).putInt("shotId", id).apply();
                Uri uri = Uri.parse("content://" + ShotProvider.AUTHORITY + "/" + name);
                Intent i = new Intent(android.provider.MediaStore.ACTION_IMAGE_CAPTURE);
                i.putExtra(android.provider.MediaStore.EXTRA_OUTPUT, uri);
                i.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION | Intent.FLAG_GRANT_READ_URI_PERMISSION);
                i.setClipData(android.content.ClipData.newRawUri("", uri));
                say("camera: opening the camera app for " + uri);
                startActivityForResult(i, 5000);
                say("camera: camera app asked");
            } catch (Throwable e) {
                say("camera: couldn't open a camera app: " + e);
                shot = null;
                prefs().edit().remove("shot").remove("shotId").apply();
                nativePicked(id, new String[0]);
                note("Couldn't open the camera (" + e.getClass().getSimpleName() + "). Take the photo with your camera app, then use Read a page.");
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == 5100) {
            // the scanner's pages: one page as its picture, several as one PDF (the reader reads
            // a PDF page by page); flattened and cropped already, so straight to reading
            final int id = prefs().getInt("scanId", 4);
            prefs().edit().remove("scanId").apply();
            GmsDocumentScanningResult r = result == RESULT_OK ? GmsDocumentScanningResult.fromActivityResultIntent(data) : null;
            if (r == null || r.getPages() == null || r.getPages().isEmpty()) {
                say("scanner: nothing scanned (result " + result + ")");
                nativePicked(id, new String[0]);
                return;
            }
            final boolean many = r.getPages().size() > 1 && r.getPdf() != null;
            final Uri u = many ? r.getPdf().getUri() : r.getPages().get(0).getImageUri();
            say("scanner: " + r.getPages().size() + " page(s)");
            new Thread(() -> {
                File dir = new File(getCacheDir(), "scanned");
                dir.mkdirs();
                File f = new File(dir, "scan-" + System.currentTimeMillis() + (many ? ".pdf" : ".jpg"));
                try (InputStream in = getContentResolver().openInputStream(u); OutputStream out = new FileOutputStream(f)) {
                    byte[] buf = new byte[65536];
                    int n;
                    while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                    nativePicked(id, new String[]{(many ? f : shrink(f, 2400)).getAbsolutePath()});
                } catch (Exception e) {
                    say("scanner: couldn't copy the scan: " + e);
                    nativePicked(id, new String[0]);
                }
            }).start();
            return;
        }
        if (request == 5000) {
            File f = shot;
            int id = shotId;
            if (f == null) {
                // a new Noodle (the old one was closed while the camera was open)
                String p = prefs().getString("shot", null);
                f = p == null ? null : new File(p);
                id = prefs().getInt("shotId", -1);
            }
            shot = null;
            prefs().edit().remove("shot").remove("shotId").apply();
            boolean ok = result == RESULT_OK && f != null && f.length() > 0;
            say("camera: result " + result + ", photo " + (f == null ? "none" : f.length() + " bytes"));
            if (!ok) {
                nativePicked(id, new String[0]);
                return;
            }
            final File photo = f;
            final int pid = id;
            // a phone camera's photo is huge (50 megapixels): shrink it here, where Android can
            // decode it at a fraction of the size, before Noodle reads it
            new Thread(() -> {
                File small = shrink(photo, 2400);
                nativePicked(pid, new String[]{small.getAbsolutePath()});
            }).start();
            return;
        }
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
                    String low = name.toLowerCase();
                    paths.add((low.endsWith(".jpg") || low.endsWith(".jpeg") || low.endsWith(".png") ? shrink(f, 2400) : f).getAbsolutePath());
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
