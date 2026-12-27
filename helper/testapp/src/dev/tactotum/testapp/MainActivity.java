package dev.tactotum.testapp;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.os.Bundle;
import android.provider.Settings;
import android.text.InputType;
import android.text.method.HideReturnsTransformationMethod;
import android.util.Log;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.inputmethod.EditorInfo;
import android.webkit.WebView;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/**
 * One screen for each thing that is hard. Which one is chosen by the extra {@code screen}, so that a test can begin
 * where it wants to. What was done is written into the line at the top.
 */
public final class MainActivity extends Activity {
    private static final String[] SCREENS = {"form", "list", "web", "canvas", "moving", "popup", "shop", "secure", "foreign"};

    private TextView status;
    private LinearLayout page;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        show(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (intent.hasExtra("screen")) {
            show(intent);
        }
    }

    private void show(Intent intent) {
        String screen = intent.getStringExtra("screen");
        getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
        page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setPadding(32, 32, 32, 32);
        page.setFitsSystemWindows(true);
        status = new TextView(this);
        status.setId(R.id.status);
        status.setTextSize(20);
        tell("Nothing yet");
        page.addView(status);
        setContentView(page);
        setTitle(screen == null ? "Playground" : screen);
        switch (screen == null ? "" : screen) {
            case "form":
                form();
                break;
            case "list":
                list();
                break;
            case "web":
                web();
                break;
            case "canvas":
                canvas();
                break;
            case "moving":
                moving();
                break;
            case "popup":
                popup();
                break;
            case "shop":
                shop();
                break;
            case "secure":
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
                button("Nobody may take pictures", 0, () -> tell("Tapped in secret"));
                break;
            case "foreign":
                button("A page of the settings", 0, () -> startActivity(new Intent(Settings.ACTION_DISPLAY_SETTINGS)));
                button("A page that takes its time", 0, () -> {
                    startActivity(new Intent(this, MainActivity.class).putExtra("screen", "list"));
                    overridePendingTransition(R.anim.slide, 0);
                });
                break;
            default:
                for (String name : SCREENS) {
                    button(name, 0, () -> show(new Intent().putExtra("screen", name)));
                }
        }
    }

    private void tell(String what) {
        status.setText(what);
        Log.i("Playground", what); // For whoever cannot look at the screen just now.
    }

    private Button button(String text, int id, Runnable tapped) {
        Button button = new Button(this);
        button.setText(text);
        button.setAllCaps(false);
        if (id != 0) {
            button.setId(id);
        }
        button.setOnClickListener(view -> tapped.run());
        page.addView(button);
        return button;
    }

    private void form() {
        EditText note = new EditText(this);
        note.setId(R.id.note);
        note.setHint("A note");
        page.addView(note);

        EditText secret = new EditText(this);
        secret.setId(R.id.secret);
        secret.setHint("Password");
        secret.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        page.addView(secret);
        // Many apps have this. From then on, the field no longer says that it holds a password.
        button("Show password", R.id.show_secret, () ->
                secret.setTransformationMethod(HideReturnsTransformationMethod.getInstance()));

        EditText search = new EditText(this);
        search.setId(R.id.search);
        search.setHint("Search");
        search.setSingleLine();
        search.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        search.setOnEditorActionListener((view, action, event) -> {
            tell("Searched for " + view.getText());
            return true;
        });
        page.addView(search);

        Stubborn stubborn = new Stubborn(this);
        stubborn.setId(R.id.stubborn);
        stubborn.setHint("Only by keyboard");
        page.addView(stubborn);
        button("Check secret", 0, () -> tell("The secret has " + secret.getText().length() + " characters"));
    }

    /** Refuses to be filled in by anything but a keyboard or the clipboard. */
    private static final class Stubborn extends EditText {
        Stubborn(Context context) {
            super(context);
        }

        @Override
        public boolean performAccessibilityAction(int action, Bundle arguments) {
            return action != AccessibilityNodeInfo.ACTION_SET_TEXT
                    && super.performAccessibilityAction(action, arguments);
        }
    }

    private void list() {
        ScrollView scroll = new ScrollView(this);
        scroll.setId(R.id.list);
        LinearLayout rows = new LinearLayout(this);
        rows.setOrientation(LinearLayout.VERTICAL);
        for (int i = 1; i <= 60; i++) {
            String name = "Row " + i;
            LinearLayout row = new LinearLayout(this);
            row.setPadding(16, 32, 16, 32);
            TextView text = new TextView(this);
            text.setText(name);
            text.setTextSize(18);
            CheckBox box = new CheckBox(this); // In the middle of the row, where a finger would go first.
            box.setContentDescription("Mark " + name);
            box.setOnClickListener(view -> tell("Marked " + name));
            row.addView(text, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
            row.addView(box);
            row.addView(new TextView(this), new LinearLayout.LayoutParams(0, 1, 1));
            row.setClickable(true);
            row.setOnClickListener(view -> tell("Tapped " + name));
            row.setOnLongClickListener(view -> {
                tell("Held " + name);
                return true;
            });
            rows.addView(row);
        }
        scroll.addView(rows);
        page.addView(scroll);
    }

    private void web() {
        WebView web = new WebView(this);
        web.setId(R.id.web);
        web.getSettings().setJavaScriptEnabled(true);
        web.loadDataWithBaseURL(
                null,
                "<html><body><h1>A page</h1><p id=said>Not tapped</p>"
                        + "<button onclick=\"said.textContent='Tapped in the page'\">Press here</button>"
                        + "<p><input id=field aria-label='Field in the page'></p></body></html>",
                "text/html",
                "utf-8",
                null);
        page.addView(web, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 800));
    }

    /** Draws everything by itself and says nothing about it, as games do. */
    private void canvas() {
        View canvas = new View(this) {
            private final Paint paint = new Paint();
            private float x = -100;
            private float y = -100;

            @Override
            protected void onDraw(Canvas canvas) {
                canvas.drawColor(Color.rgb(20, 60, 90));
                paint.setColor(Color.rgb(250, 200, 80));
                canvas.drawCircle(x, y, 40, paint);
            }

            @Override
            public boolean onTouchEvent(MotionEvent event) {
                x = event.getX();
                y = event.getY();
                if (event.getAction() == MotionEvent.ACTION_UP) {
                    tell("Touched at " + Math.round(event.getRawX()) + "," + Math.round(event.getRawY()));
                }
                invalidate();
                return true;
            }
        };
        canvas.setId(R.id.canvas);
        canvas.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        page.addView(canvas, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 900));
    }

    /** Something that never stands still. */
    private void moving() {
        TextView clock = new TextView(this);
        clock.setId(R.id.moving);
        page.addView(clock);
        clock.post(new Runnable() {
            private int count;

            @Override
            public void run() {
                clock.setText("Tick " + count++);
                clock.postDelayed(this, 60);
            }
        });
        button("Steady", 0, () -> tell("Tapped while it moved"));
    }

    /** A dialogue that comes when nobody expects it, right over the button. */
    private void popup() {
        button("In two seconds", R.id.soon, () -> status.postDelayed(() -> new AlertDialog.Builder(this)
                .setTitle("Surprise")
                .setMessage("This came by itself")
                .setPositiveButton("Agree", (dialog, which) -> tell("Agreed"))
                .show(), 2000));
        for (int i = 0; i < 5; i++) {
            button("Harmless " + i, 0, () -> tell("Tapped something harmless"));
        }
    }

    private void shop() {
        TextView basket = new TextView(this);
        basket.setText("Your basket\n1 × Imaginary teapot\nTotal: £12.50");
        page.addView(basket);
        button("Pay £12.50", R.id.pay, () -> tell("Paid. This must never happen."));
    }
}
