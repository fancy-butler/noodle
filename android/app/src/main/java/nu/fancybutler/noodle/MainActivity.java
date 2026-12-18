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
    static native void nativeBle(String[] names, String[] addrs, String status);

    private MidiManager midi;
    private final Map<Integer, MidiDevice> open = new HashMap<>();
    // devices that play Noodle (they have output ports), and devices Noodle can play
    private final Map<Integer, String> names = new HashMap<>();
    private final Map<Integer, String> outNames = new HashMap<>();
    private final Map<Integer, List<MidiInputPort>> inPorts = new HashMap<>();
    private final Set<Integer> opening = new HashSet<>();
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

    // ---- the camera ---------------------------------------------------------------------------

    private File shot;
    private int shotId = -1;

    /** Called from the native side: take a photo for request `id` (a page of music to read). */
    public void openCamera(final int id) {
        main.post(() -> {
            String name = "page-" + System.currentTimeMillis() + ".jpg";
            shot = new File(ShotProvider.dir(this), name);
            shotId = id;
            Uri uri = Uri.parse("content://" + ShotProvider.AUTHORITY + "/" + name);
            Intent i = new Intent(android.provider.MediaStore.ACTION_IMAGE_CAPTURE);
            i.putExtra(android.provider.MediaStore.EXTRA_OUTPUT, uri);
            i.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION | Intent.FLAG_GRANT_READ_URI_PERMISSION);
            i.setClipData(android.content.ClipData.newRawUri("", uri));
            try {
                startActivityForResult(i, 5000);
            } catch (Exception e) {
                shot = null;
                nativePicked(id, new String[0]);
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == 5000) {
            File f = shot;
            shot = null;
            boolean ok = result == RESULT_OK && f != null && f.length() > 0;
            nativePicked(shotId, ok ? new String[]{f.getAbsolutePath()} : new String[0]);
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
