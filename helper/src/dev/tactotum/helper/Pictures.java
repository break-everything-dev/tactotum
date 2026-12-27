package dev.tactotum.helper;

import android.graphics.Bitmap;
import java.io.ByteArrayOutputStream;

/** Takes pictures of the screen and makes them small before they travel. */
final class Pictures {
    /** Good enough to read small print, and a quarter of what the best quality takes. */
    private static final int QUALITY = 80;

    /** A picture as a file. */
    static final class Picture {
        final byte[] bytes;
        final int width;
        final int height;

        Picture(byte[] bytes, int width, int height) {
            this.bytes = bytes;
            this.width = width;
            this.height = height;
        }
    }

    private final Automation automation;

    Pictures(Automation automation) {
        this.automation = automation;
    }

    Picture take(int longest, boolean exact) throws Refused {
        Bitmap shot = automation.ui.takeScreenshot();
        if (shot == null) {
            throw new Refused(Refused.OTHER, "the phone gives no picture");
        }
        float scale = Math.min(1f, (float) longest / Math.max(shot.getWidth(), shot.getHeight()));
        int width = Math.max(1, Math.round(shot.getWidth() * scale));
        int height = Math.max(1, Math.round(shot.getHeight() * scale));
        // The picture lives in the memory of the graphics chip, which can neither be scaled nor packed.
        Bitmap plain = shot.getConfig() == Bitmap.Config.HARDWARE ? shot.copy(Bitmap.Config.ARGB_8888, false) : shot;
        Bitmap small = scale < 1f ? Bitmap.createScaledBitmap(plain, width, height, true) : plain;
        ByteArrayOutputStream file = new ByteArrayOutputStream(256 * 1024);
        small.compress(exact ? Bitmap.CompressFormat.PNG : Bitmap.CompressFormat.JPEG, QUALITY, file);
        shot.recycle();
        plain.recycle();
        small.recycle();
        return new Picture(file.toByteArray(), width, height);
    }
}
