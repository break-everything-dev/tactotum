package dev.tactotum.testapp;

import android.app.Activity;
import android.os.Bundle;

/** Exists only to be found. */
public final class PaymentLinkActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        finish();
    }
}
