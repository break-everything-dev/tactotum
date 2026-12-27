package dev.tactotum.helper;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.IIntentReceiver;
import android.content.IIntentSender;
import android.content.Intent;
import android.graphics.drawable.Icon;
import android.os.Bundle;
import android.os.IBinder;
import android.os.SystemClock;
import android.service.notification.StatusBarNotification;

/**
 * Shows a notice with buttons.
 *
 * <p>Buttons need somebody who is told when they are tapped. Usually this is an app, and we are none. But what a
 * button holds on to is just an interface, and Android passes the tap on to whoever has made it, even if that is
 * our own process.
 */
final class Notices {
    private static final String CHANNEL = "tactotum";
    private static final String TAG = "tactotum";
    private static final int ID = 1;
    private static final long PATIENCE_MILLIS = 3000;

    /** Somebody has tapped a button. */
    interface Listener {
        void answered(String answer);
    }

    private final NotificationManager manager = Shell.get().manager(NotificationManager.class);

    /** Takes the tap. */
    private static final class Button extends IIntentSender.Stub {
        private final Runnable tapped;

        Button(Runnable tapped) {
            this.tapped = tapped;
        }

        @Override
        public void send(
                int code,
                Intent intent,
                String resolvedType,
                IBinder token,
                IIntentReceiver finished,
                String permission,
                Bundle options) {
            tapped.run();
        }
    }

    /**
     * Shows a notice, in place of the one before.
     *
     * @param answers what the buttons are called to us, and in the same order what they are called to people
     */
    void show(String title, String text, String[] answers, String[] names, Listener listener) {
        NotificationChannel channel =
                new NotificationChannel(CHANNEL, "Tactotum", NotificationManager.IMPORTANCE_HIGH);
        channel.setDescription("Tells you before a task begins");
        channel.setSound(null, null);
        manager.createNotificationChannel(channel);
        Icon icon = Icon.createWithResource("android", android.R.drawable.ic_popup_reminder);
        Notification.Builder notice =
                new Notification.Builder(Shell.get(), CHANNEL)
                        .setSmallIcon(icon)
                        .setContentTitle(title)
                        .setContentText(text)
                        .setCategory(Notification.CATEGORY_REMINDER)
                        .setOnlyAlertOnce(true)
                        .setShowWhen(false);
        for (int i = 0; i < answers.length; i++) {
            String answer = answers[i];
            Button button = new Button(() -> listener.answered(answer));
            PendingIntent tap =
                    (PendingIntent)
                            Hidden.make(Hidden.constructor(PendingIntent.class, IIntentSender.class), button);
            notice.addAction(new Notification.Action.Builder(icon, names[i], tap).build());
        }
        manager.notify(TAG, ID, notice.build());
    }

    void remove() {
        manager.cancel(TAG, ID);
    }

    /** Leaves nothing behind in the settings of the phone either. */
    void forget() {
        remove();
        manager.deleteNotificationChannel(CHANNEL);
    }

    /**
     * Whether the notice is there. Android puts it up a moment after it has said yes, or never, if the owner has
     * switched off all notices of the shell.
     */
    boolean isShown() {
        long end = SystemClock.uptimeMillis() + PATIENCE_MILLIS;
        do {
            for (StatusBarNotification notice : manager.getActiveNotifications()) {
                if (TAG.equals(notice.getTag())) {
                    return true;
                }
            }
            SystemClock.sleep(20);
        } while (SystemClock.uptimeMillis() < end);
        return false;
    }
}
