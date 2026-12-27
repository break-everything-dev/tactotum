package dev.tactotum.helper;

import android.app.KeyguardManager;
import android.content.Context;
import android.graphics.Rect;
import android.hardware.display.DisplayManager;
import android.media.AudioManager;
import android.os.BatteryManager;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.IBinder;
import android.os.ParcelFileDescriptor;
import android.os.PowerManager;
import android.os.SystemClock;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.json.JSONException;
import org.json.JSONObject;

/** What the phone is doing: awake or asleep, locked or open, in use or left alone. */
final class State {
    private static final Pattern LAST_USE = Pattern.compile("[Ll]astUserActivityTime=\\d+ \\((\\d+) ms ago\\)");

    /** What Android writes down as activity up to so long after a gesture of ours was not a person. */
    private static final long OURS_MILLIS = 1500;

    private final PowerManager power;
    private final KeyguardManager keyguard;
    private final AudioManager audio;
    private final BatteryManager battery;
    private final Glass glass;
    private final Windows windows;
    private PowerManager.WakeLock light;
    private volatile long acted;
    private long person;

    State(Glass glass, Windows windows) {
        Context context = Shell.get();
        this.glass = glass;
        this.windows = windows;
        power = context.getSystemService(PowerManager.class);
        Log.attempt("introduce ourselves to the power manager",
                () -> Hidden.write(power, PowerManager.class, "mContext", context));
        keyguard = context.getSystemService(KeyguardManager.class);
        audio = context.getSystemService(AudioManager.class);
        battery = context.getSystemService(BatteryManager.class);
        person = SystemClock.uptimeMillis() - lastUse();
    }

    /** Tells whenever the screen goes on or off. */
    void listen(Runnable changed) {
        HandlerThread thread = new HandlerThread("display");
        thread.start();
        DisplayManager displays = Shell.get().getSystemService(DisplayManager.class);
        displays.registerDisplayListener(
                new DisplayManager.DisplayListener() {
                    private boolean awake = isAwake();

                    @Override
                    public void onDisplayAdded(int id) {}

                    @Override
                    public void onDisplayRemoved(int id) {}

                    @Override
                    public void onDisplayChanged(int id) {
                        if (awake != isAwake()) {
                            awake = !awake;
                            changed.run();
                        }
                    }
                },
                new Handler(thread.getLooper()));
    }

    boolean isAwake() {
        return power.isInteractive();
    }

    /** The lock screen is in front, whether or not it wants a code. */
    boolean isCovered() {
        return keyguard.isKeyguardLocked();
    }

    /** The lock screen wants a code. */
    boolean isLocked() {
        return keyguard.isKeyguardLocked() && keyguard.isDeviceLocked();
    }

    /** What happens now is not a person. */
    void acted() {
        acted = SystemClock.uptimeMillis();
    }

    /** Keeps the screen on, or lets it go dark again. It goes with us if we die. */
    synchronized void stayAwake(boolean on) {
        if (light == null) {
            light = power.newWakeLock(PowerManager.SCREEN_BRIGHT_WAKE_LOCK, "tactotum:work");
            light.setReferenceCounted(false);
        }
        if (on) {
            light.acquire();
        } else {
            light.release();
        }
    }

    JSONObject tell() throws JSONException {
        long now = SystemClock.uptimeMillis();
        long used = now - lastUse();
        synchronized (this) {
            if (used > acted + OURS_MILLIS) {
                person = used;
            }
            person = Math.max(person, glass.last());
        }
        Rect screen = windows.screen();
        return new JSONObject()
                .put("awake", isAwake())
                .put("locked", isLocked())
                .put("idle_seconds", Math.max(0, now - person) / 1000)
                .put("in_call", audio.getMode() != AudioManager.MODE_NORMAL)
                .put("battery", battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY))
                .put("charging", battery.isCharging())
                .put("size", new JSONObject().put("width", screen.width()).put("height", screen.height()));
    }

    /** How long ago the phone was last used, in milliseconds. Only the report of the power manager tells. */
    private static long lastUse() {
        try {
            ParcelFileDescriptor[] pipe = ParcelFileDescriptor.createPipe();
            IBinder service = (IBinder) Hidden.call(
                    Hidden.method(Hidden.type("android.os.ServiceManager"), "getService", String.class), null, "power");
            service.dumpAsync(pipe[1].getFileDescriptor(), new String[0]);
            pipe[1].close();
            try (BufferedReader report =
                    new BufferedReader(
                            new InputStreamReader(new ParcelFileDescriptor.AutoCloseInputStream(pipe[0])))) {
                long latest = Long.MAX_VALUE;
                for (String line = report.readLine(); line != null; line = report.readLine()) {
                    Matcher found = LAST_USE.matcher(line);
                    if (found.find()) {
                        latest = Math.min(latest, Long.parseLong(found.group(1)));
                    }
                }
                return latest == Long.MAX_VALUE ? 0 : latest;
            }
        } catch (IOException | android.os.RemoteException e) {
            Log.warn("could not ask when the phone was last used", e);
            return 0;
        }
    }
}
