package dev.tactotum.helper;

import android.graphics.Point;
import android.os.Process;
import android.os.SystemClock;
import android.view.Surface;
import java.io.BufferedReader;
import java.io.DataInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Feels real fingers on the glass.
 *
 * <p>The kernel tells every touch to whoever reads {@code /dev/input}, which {@code shell} may. What we inject
 * ourselves does not come from there, so whatever does is a person.
 */
final class Glass {
    /** Somebody who wants to know about fingers. */
    interface Listener {
        /** A finger has come down. */
        void down(Point at, long time);

        /** The finger has moved. */
        void move(Point at, long time);

        /** The finger has left. */
        void up(Point at, long time);
    }

    private static final int EV_SYN = 0;
    private static final int EV_KEY = 1;
    private static final int EV_ABS = 3;
    private static final int KEY_POWER = 116;
    private static final int BTN_TOUCH = 0x14a;
    private static final int ABS_X = 0;
    private static final int ABS_Y = 1;
    private static final int ABS_MT_SLOT = 0x2f;
    private static final int ABS_MT_POSITION_X = 0x35;
    private static final int ABS_MT_POSITION_Y = 0x36;
    private static final int ABS_MT_TRACKING_ID = 0x39;

    /** A device that tells about fingers or about the power button. */
    private static final class Source {
        String path;
        boolean touch;
        boolean power;
        int[] x;
        int[] y;
    }

    private final Windows windows;
    private volatile Listener listener;
    private volatile Runnable onFinger = () -> {};
    private volatile long last;
    private volatile long left;
    private volatile boolean watching;
    private volatile boolean takenOver;
    private final CountDownLatch found = new CountDownLatch(1);
    private volatile boolean works;

    Glass(Windows windows) {
        this.windows = windows;
    }

    /** Begins to feel. From now on, for as long as we live. */
    void start(Runnable onFinger) {
        this.onFinger = onFinger;
        Thread finder = new Thread(() -> {
            List<Source> sources = find();
            for (Source source : sources) {
                works |= source.touch && new File(source.path).canRead();
            }
            found.countDown();
            for (Source source : sources) {
                Thread reader = new Thread(() -> read(source), "glass " + source.path);
                reader.setDaemon(true);
                reader.start();
            }
        }, "glass");
        finder.setDaemon(true);
        finder.start();
    }

    /** Somebody works with the phone through us. From now on a person's finger ends that. */
    void watch(boolean on) {
        takenOver = false;
        watching = on;
    }

    boolean isTakenOver() {
        return takenOver;
    }

    /** We can feel fingers at all. */
    boolean works() throws InterruptedException {
        return found.await(5, TimeUnit.SECONDS) && works;
    }

    /** When a person last touched the glass or pressed the button, or 0 if not since we were started. */
    long last() {
        return last;
    }

    /** When a finger last left the glass. */
    long left() {
        return left;
    }

    void listen(Listener listener) {
        this.listener = listener;
    }

    private void person() {
        last = SystemClock.uptimeMillis();
        if (watching && !takenOver) {
            takenOver = true;
        }
        onFinger.run();
    }

    /** Asks {@code getevent} once which devices there are: Java has no way to ask the kernel. */
    private static List<Source> find() {
        List<Source> sources = new ArrayList<>();
        Pattern device = Pattern.compile("add device \\d+: (/dev/input/\\S+)");
        Pattern axis = Pattern.compile("([0-9a-f]{4})\\s*: value -?\\d+, min (-?\\d+), max (-?\\d+)");
        try {
            java.lang.Process getevent = new ProcessBuilder("getevent", "-p").redirectErrorStream(true).start();
            try (BufferedReader lines = new BufferedReader(new InputStreamReader(getevent.getInputStream()))) {
                Source source = null;
                boolean keys = false;
                for (String line = lines.readLine(); line != null; line = lines.readLine()) {
                    Matcher found = device.matcher(line);
                    if (found.find()) {
                        source = new Source();
                        source.path = found.group(1);
                        sources.add(source);
                        continue;
                    }
                    if (source == null) {
                        continue;
                    }
                    if (line.contains("KEY (0001)")) {
                        keys = true;
                    } else if (line.contains(" (000") || line.contains("input props")) {
                        keys = false;
                    }
                    source.power |= keys && line.matches(".*\\b0074\\b.*");
                    Matcher range = axis.matcher(line);
                    while (range.find()) {
                        int code = Integer.parseInt(range.group(1), 16);
                        int[] limits = {Integer.parseInt(range.group(2)), Integer.parseInt(range.group(3))};
                        if (code == ABS_MT_POSITION_X || (code == ABS_X && source.x == null)) {
                            source.x = limits;
                        } else if (code == ABS_MT_POSITION_Y || (code == ABS_Y && source.y == null)) {
                            source.y = limits;
                        }
                    }
                }
            }
        } catch (IOException e) {
            Log.warn("could not look for the glass", e);
        }
        for (Source source : sources) {
            source.touch = source.x != null && source.y != null && source.x[1] > source.x[0] && source.y[1] > source.y[0];
        }
        sources.removeIf(source -> !source.touch && !source.power);
        return sources;
    }

    private void read(Source source) {
        int size = Process.is64Bit() ? 24 : 16;
        byte[] bytes = new byte[size];
        ByteBuffer event = ByteBuffer.wrap(bytes).order(ByteOrder.nativeOrder());
        try (DataInputStream events = new DataInputStream(new FileInputStream(source.path))) {
            Finger finger = new Finger(source);
            while (true) {
                events.readFully(bytes);
                int type = event.getShort(size - 8) & 0xffff;
                int code = event.getShort(size - 6) & 0xffff;
                int value = event.getInt(size - 4);
                if (type == EV_KEY && code == KEY_POWER && value == 1) {
                    person();
                } else if (source.touch) {
                    finger.hear(type, code, value);
                }
            }
        } catch (IOException e) {
            Log.warn("the glass is not to be felt any more", e);
        }
    }

    /** Follows the first finger. More than one means something that we cannot repeat anyway. */
    private final class Finger {
        private final Source source;
        private int slot;
        private boolean wantsDown;
        private boolean wantsUp;
        private boolean isDown;
        private boolean moved;
        private int x;
        private int y;

        Finger(Source source) {
            this.source = source;
        }

        void hear(int type, int code, int value) {
            if (type == EV_ABS && code == ABS_MT_SLOT) {
                slot = value;
            } else if (type == EV_KEY && code == BTN_TOUCH) {
                wantsDown |= value == 1;
                wantsUp |= value == 0;
            } else if (type == EV_ABS && slot == 0) {
                if (code == ABS_MT_TRACKING_ID) {
                    wantsDown |= value >= 0;
                    wantsUp |= value < 0;
                } else if (code == ABS_MT_POSITION_X || code == ABS_X) {
                    x = value;
                    moved = true;
                } else if (code == ABS_MT_POSITION_Y || code == ABS_Y) {
                    y = value;
                    moved = true;
                }
            } else if (type == EV_SYN && code == 0) {
                report();
            }
        }

        private void report() {
            Listener to = listener;
            long now = SystemClock.uptimeMillis();
            if (wantsDown && !isDown) {
                isDown = true;
                person();
                if (to != null) {
                    to.down(onScreen(source, x, y), now);
                }
            } else if (moved && isDown && to != null) {
                to.move(onScreen(source, x, y), now);
            }
            if (wantsUp && isDown) {
                isDown = false;
                last = now;
                left = now;
                if (to != null) {
                    to.up(onScreen(source, x, y), now);
                }
            }
            wantsDown = false;
            wantsUp = false;
            moved = false;
        }
    }

    /** The glass does not know that the phone was turned: its corner is where it was built in. */
    private Point onScreen(Source source, int x, int y) {
        float across = (float) (x - source.x[0]) / (source.x[1] - source.x[0]);
        float down = (float) (y - source.y[0]) / (source.y[1] - source.y[0]);
        float turned;
        switch (windows.display().getRotation()) {
            case Surface.ROTATION_90:
                turned = across;
                across = down;
                down = 1 - turned;
                break;
            case Surface.ROTATION_180:
                across = 1 - across;
                down = 1 - down;
                break;
            case Surface.ROTATION_270:
                turned = across;
                across = 1 - down;
                down = turned;
                break;
            default:
        }
        int width = windows.screen().width();
        int height = windows.screen().height();
        return new Point(
                Math.min(width - 1, Math.max(0, Math.round(across * width))),
                Math.min(height - 1, Math.max(0, Math.round(down * height))));
    }
}
