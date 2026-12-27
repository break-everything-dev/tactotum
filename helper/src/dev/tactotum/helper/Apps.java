package dev.tactotum.helper;

import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.content.pm.ServiceInfo;
import android.content.res.XmlResourceParser;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.IBinder;
import java.io.IOException;
import java.lang.reflect.Method;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

/** Knows the apps that can be opened, what they say about money, and opens them. */
final class Apps {
    /** Links that ask for money. */
    private static final String[] PAYMENT_LINKS = {
        "upi://pay", "bitcoin:x", "ethereum:x", "lightning:x", "litecoin:x", "monero:x", "solana:x", "payto://iban/x",
        "tez://upi", "phonepe://pay", "paytmmp://pay", "swish://payment", "bitcoincash:x", "dogecoin:x"
    };

    /** The current user, as {@code startActivityAsUser} wants it. */
    private static final int USER_CURRENT = -2;

    /** One app. */
    static final class App {
        final String owner;
        final long changed;
        String label = "";
        String version = "";
        boolean paysByNfc;
        boolean opensPaymentLinks;

        App(String owner, long changed) {
            this.owner = owner;
            this.changed = changed;
        }
    }

    private final PackageManager packages = Shell.get().getPackageManager();
    private final Object activities = Hidden.service("activity", "android.app.IActivityManager");
    private Map<String, App> known = new HashMap<>();

    /** All apps that have an icon, by package. Names are only read again for apps that have changed. */
    synchronized Map<String, App> list() {
        Set<String> payers = new HashSet<>();
        for (String link : PAYMENT_LINKS) {
            Intent open = new Intent(Intent.ACTION_VIEW, Uri.parse(link));
            for (ResolveInfo info : packages.queryIntentActivities(open, PackageManager.MATCH_DEFAULT_ONLY)) {
                payers.add(info.activityInfo.packageName);
            }
        }
        Set<String> cards = cards();
        Map<String, App> apps = new TreeMap<>();
        Intent icons = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        for (ResolveInfo info : packages.queryIntentActivities(icons, 0)) {
            String owner = info.activityInfo.packageName;
            if (!apps.containsKey(owner)) {
                App app = read(owner, info);
                app.paysByNfc = cards.contains(owner);
                app.opensPaymentLinks = payers.contains(owner);
                apps.put(owner, app);
            }
        }
        known = apps;
        return apps;
    }

    private App read(String owner, ResolveInfo info) {
        PackageInfo about = null;
        try {
            about = packages.getPackageInfo(owner, 0);
        } catch (PackageManager.NameNotFoundException e) {
            // It was removed at this very moment.
        }
        long changed = about == null ? 0 : about.lastUpdateTime;
        App before = known.get(owner);
        if (before != null && before.changed == changed) {
            return before;
        }
        App app = new App(owner, changed);
        app.label = String.valueOf(info.loadLabel(packages));
        app.version = about == null || about.versionName == null ? "" : about.versionName;
        return app;
    }

    /** Apps that can pay at a till. */
    private Set<String> cards() {
        Set<String> owners = new HashSet<>();
        String[][] kinds = {
            {"android.nfc.cardemulation.action.HOST_APDU_SERVICE", "android.nfc.cardemulation.host_apdu_service"},
            {
                "android.nfc.cardemulation.action.OFF_HOST_APDU_SERVICE",
                "android.nfc.cardemulation.off_host_apdu_service"
            },
        };
        for (String[] kind : kinds) {
            List<ResolveInfo> services =
                    packages.queryIntentServices(
                            new Intent(kind[0]),
                            PackageManager.GET_META_DATA | PackageManager.MATCH_DISABLED_COMPONENTS);
            for (ResolveInfo info : services) {
                if (isForPayment(info.serviceInfo, kind[1])) {
                    owners.add(info.serviceInfo.packageName);
                }
            }
        }
        return owners;
    }

    private boolean isForPayment(ServiceInfo service, String description) {
        try (XmlResourceParser xml = service.loadXmlMetaData(packages, description)) {
            if (xml == null) {
                return false;
            }
            for (int at = xml.next(); at != XmlPullParser.END_DOCUMENT; at = xml.next()) {
                if (at == XmlPullParser.START_TAG
                        && xml.getName().equals("aid-group")
                        && "payment"
                                .equals(
                                        xml.getAttributeValue(
                                                "http://schemas.android.com/apk/res/android", "category"))) {
                    return true;
                }
            }
            return false;
        } catch (XmlPullParserException | IOException | RuntimeException e) {
            Log.warn("could not read what a card service is for", e);
            return true; // It is one, so better be careful.
        }
    }

    /**
     * Brings an app to the front.
     *
     * @param afresh at its first page, and what was open in it is closed. Otherwise it comes as it was left, as a tap on
     *     its icon does it.
     */
    void open(String owner, boolean afresh) throws Refused {
        Intent intent = packages.getLaunchIntentForPackage(owner);
        if (intent == null) {
            throw new Refused(Refused.NO_SUCH_APP, owner);
        }
        ComponentName name = intent.getComponent();
        Intent icon =
                new Intent(Intent.ACTION_MAIN)
                        .addCategory(Intent.CATEGORY_LAUNCHER)
                        .setComponent(name)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        .addFlags(
                                afresh
                                        ? Intent.FLAG_ACTIVITY_CLEAR_TASK
                                        : Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
        Method start =
                Hidden.method(
                        activities.getClass(),
                        "startActivityAsUser",
                        Hidden.type("android.app.IApplicationThread"),
                        String.class,
                        Intent.class,
                        String.class,
                        IBinder.class,
                        String.class,
                        int.class,
                        int.class,
                        Hidden.type("android.app.ProfilerInfo"),
                        Bundle.class,
                        int.class);
        int result =
                (Integer)
                        Hidden.call(
                                start, activities, null, Shell.PACKAGE, icon, null, null, null, 0, 0, null, null,
                                USER_CURRENT);
        if (result < 0) { // Whatever is zero or more has brought it to the front.
            throw new Refused(Refused.NO_SUCH_APP, owner);
        }
    }
}
