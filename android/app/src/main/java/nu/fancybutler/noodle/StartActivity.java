// Noodle on Android — the door. It leaves a mark, then opens Noodle; Noodle wipes the mark once
// it has drawn its first screen. If the mark is still there next time, Noodle died on the way up
// (an old graphics chip, a missing piece of Android…), so instead of crashing again this shows
// what Android logged about it, with a button to share it.
// Copyright (C) 2026 Fancy Butler. GPL-3.0-or-later.
package nu.fancybutler.noodle;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.graphics.Color;
import android.os.Build;
import android.os.Bundle;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStreamReader;

public class StartActivity extends Activity {
    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        File mark = new File(getFilesDir(), "starting");
        if (mark.exists()) {
            String log = grabLog();
            mark.delete();
            show(log);
        } else {
            open(mark);
        }
    }

    private void open(File mark) {
        try {
            new FileOutputStream(mark).close();
        } catch (Exception e) {
            // no mark, no safety net: open anyway
        }
        startActivity(new Intent(this, MainActivity.class));
        finish();
        overridePendingTransition(0, 0);
    }

    /** What Android logged for this app lately (an app may read its own lines). */
    private String grabLog() {
        StringBuilder sb = new StringBuilder();
        sb.append("Noodle ").append(versionName()).append(" didn't start.\n");
        sb.append("Device: ").append(Build.MANUFACTURER).append(' ').append(Build.MODEL)
          .append(", Android ").append(Build.VERSION.RELEASE).append(" (API ").append(Build.VERSION.SDK_INT).append(")")
          .append(", ").append(String.join(" ", Build.SUPPORTED_ABIS)).append("\n\n");
        try {
            Process p = Runtime.getRuntime().exec(new String[] {"logcat", "-d", "-v", "time", "-t", "800"});
            BufferedReader r = new BufferedReader(new InputStreamReader(p.getInputStream()));
            String line;
            while ((line = r.readLine()) != null) {
                sb.append(line).append('\n');
            }
        } catch (Exception e) {
            sb.append("(couldn't read the log: ").append(e).append(")\n");
        }
        String s = sb.toString();
        try {
            FileOutputStream f = new FileOutputStream(new File(getFilesDir(), "startup-crash.txt"));
            f.write(s.getBytes("UTF-8"));
            f.close();
        } catch (Exception e) {
            // the screen still shows it
        }
        return s;
    }

    private String versionName() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (Exception e) {
            return "";
        }
    }

    private void show(final String log) {
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setBackgroundColor(Color.rgb(0x16, 0x17, 0x1b));
        col.setPadding(32, 32, 32, 32);
        TextView head = new TextView(this);
        head.setText("Noodle stopped while starting last time.\nShare this log with whoever helps you with Noodle, then try again.");
        head.setTextColor(Color.rgb(0xff, 0x8c, 0x2a));
        head.setTextSize(18);
        col.addView(head);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        Button share = new Button(this);
        share.setText("Share the log");
        share.setOnClickListener(v -> {
            Intent i = new Intent(Intent.ACTION_SEND);
            i.setType("text/plain");
            i.putExtra(Intent.EXTRA_SUBJECT, "Noodle didn't start");
            // the end of the log is the part that matters; intents have a size limit
            i.putExtra(Intent.EXTRA_TEXT, log.length() > 90000 ? log.substring(0, 1500) + "\n…\n" + log.substring(log.length() - 88000) : log);
            startActivity(Intent.createChooser(i, "Share the log"));
        });
        row.addView(share);
        Button copy = new Button(this);
        copy.setText("Copy");
        copy.setOnClickListener(v -> {
            ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText("Noodle log", log.length() > 200000 ? log.substring(log.length() - 200000) : log));
            }
        });
        row.addView(copy);
        Button again = new Button(this);
        again.setText("Try again");
        again.setOnClickListener(v -> open(new File(getFilesDir(), "starting")));
        row.addView(again);
        col.addView(row);
        ScrollView sv = new ScrollView(this);
        TextView body = new TextView(this);
        // the last lines first in view: that's where the crash is
        body.setText(log.length() > 60000 ? log.substring(log.length() - 60000) : log);
        body.setTextColor(Color.rgb(0xdd, 0xdd, 0xdd));
        body.setTextSize(11);
        body.setTypeface(android.graphics.Typeface.MONOSPACE);
        body.setTextIsSelectable(true);
        sv.addView(body);
        col.addView(sv, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        setContentView(col);
        sv.post(() -> sv.fullScroll(ScrollView.FOCUS_DOWN));
    }
}
