package __PACKAGE__;

import android.app.Activity;
import android.app.UiModeManager;
import android.content.Context;
import android.content.Intent;
import android.content.res.AssetFileDescriptor;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Matrix;
import android.graphics.SurfaceTexture;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaPlayer;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.DisplayMetrics;
import android.util.TypedValue;
import android.view.DisplayCutout;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.Surface;
import android.view.TextureView;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Iterator;
import java.util.Locale;

/**
 * Plays the clean text-free vertical intro movie from assets/intro/biomass_intro.mp4
 * with localized overlays loaded from assets/intro/captions.json before launching MainActivity.
 */
public class IntroActivity extends Activity implements TextureView.SurfaceTextureListener {
    private static final String VIDEO_ASSET = "intro/biomass_intro.mp4";
    private static final String CAPTIONS_ASSET = "intro/captions.json";

    private static final int MIDNIGHT_BG = Color.rgb(11, 17, 36);
    private static final int MIDNIGHT_PANEL = Color.argb(215, 20, 29, 56);
    private static final int CHAMPAGNE_GOLD = Color.rgb(255, 212, 102);
    private static final int CHAMPAGNE_SOFT = Color.rgb(255, 234, 176);
    private static final int FROST_WHITE = Color.rgb(238, 246, 255);
    private static final int EMERALD_TITLE = Color.rgb(228, 255, 240);
    private static final int EMERALD_GLOW = Color.rgb(16, 224, 132);

    private TextureView textureView;
    private MediaPlayer mediaPlayer;
    private Surface videoSurface;
    private AssetFileDescriptor afd;
    private AudioManager audioManager;
    private Object audioFocusRequest;
    private Object backCallbackHandle;

    private TextView eyebrowView;
    private LinearLayout captionBox;
    private TextView line1View;
    private TextView line2View;
    private LinearLayout titleTopBox;
    private LinearLayout titleBottomBox;
    private TextView ctaView;
    private TextView skipView;

    private JSONArray scenesJson;
    private JSONObject titleCardJson;
    private String skipLabel = "Skip";

    private final Handler uiHandler = new Handler(Looper.getMainLooper());
    private int activeSceneIdx = -1;
    private int videoWidth = 720;
    private int videoHeight = 1280;
    private int resumePositionMs = 0;
    private boolean isTv = false;
    private boolean launchedGame = false;
    private boolean exiting = false;

    private final Runnable tickRunnable = new Runnable() {
        @Override
        public void run() {
            if (launchedGame || exiting) {
                return;
            }
            updateOverlays();
            uiHandler.postDelayed(this, 60);
        }
    };

    private static final class Api26Audio {
        static Object requestFocus(AudioManager am, AudioManager.OnAudioFocusChangeListener listener) {
            AudioAttributes attrs = new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_GAME)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                    .build();
            AudioFocusRequest req = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
                    .setAudioAttributes(attrs)
                    .setOnAudioFocusChangeListener(listener)
                    .build();
            am.requestAudioFocus(req);
            return req;
        }

        static void abandonFocus(AudioManager am, Object req) {
            am.abandonAudioFocusRequest((AudioFocusRequest) req);
        }
    }

    private static final class Api28Cutout {
        static void enableShortEdges(Window window) {
            WindowManager.LayoutParams lp = window.getAttributes();
            lp.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            window.setAttributes(lp);
        }

        static int[] getCutoutInsets(WindowInsets insets) {
            DisplayCutout cutout = insets.getDisplayCutout();
            if (cutout == null) {
                return new int[]{0, 0, 0, 0};
            }
            return new int[]{
                    cutout.getSafeInsetLeft(),
                    cutout.getSafeInsetTop(),
                    cutout.getSafeInsetRight(),
                    cutout.getSafeInsetBottom()
            };
        }
    }

    private static final class Api33Back {
        static Object register(final IntroActivity activity) {
            android.window.OnBackInvokedCallback cb = new android.window.OnBackInvokedCallback() {
                @Override
                public void onBackInvoked() {
                    activity.exitApp();
                }
            };
            activity.getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, cb
            );
            return cb;
        }

        static void unregister(final IntroActivity activity, Object handle) {
            activity.getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(
                    (android.window.OnBackInvokedCallback) handle
            );
        }
    }

    private static final class Api34Transition {
        static void applyFade(Activity activity) {
            activity.overrideActivityTransition(
                    Activity.OVERRIDE_TRANSITION_CLOSE,
                    android.R.anim.fade_in,
                    android.R.anim.fade_out
            );
        }
    }

    private final AudioManager.OnAudioFocusChangeListener audioFocusListener =
            new AudioManager.OnAudioFocusChangeListener() {
                @Override
                public void onAudioFocusChange(int focusChange) {
                    if (mediaPlayer == null) {
                        return;
                    }
                    try {
                        if (focusChange == AudioManager.AUDIOFOCUS_LOSS
                                || focusChange == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                            mediaPlayer.setVolume(0f, 0f);
                        } else if (focusChange == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK) {
                            mediaPlayer.setVolume(0.25f, 0.25f);
                        } else if (focusChange == AudioManager.AUDIOFOCUS_GAIN) {
                            mediaPlayer.setVolume(1f, 1f);
                        }
                    } catch (IllegalStateException ignored) {
                    }
                }
            };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        requestWindowFeature(Window.FEATURE_NO_TITLE);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (Build.VERSION.SDK_INT >= 28) {
            Api28Cutout.enableShortEdges(getWindow());
        }
        hideSystemBars();

        UiModeManager uiModeManager = (UiModeManager) getSystemService(Context.UI_MODE_SERVICE);
        isTv = uiModeManager != null
                && uiModeManager.getCurrentModeType() == Configuration.UI_MODE_TYPE_TELEVISION;
        audioManager = (AudioManager) getSystemService(Context.AUDIO_SERVICE);

        if (Build.VERSION.SDK_INT >= 33) {
            backCallbackHandle = Api33Back.register(this);
        }

        loadLocalizedCaptions();
        buildLayout();
        textureView.setSurfaceTextureListener(this);
    }

    private void hideSystemBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController ctrl = getWindow().getInsetsController();
            if (ctrl != null) {
                ctrl.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                ctrl.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
            );
        }
    }

    private int dp(float value) {
        return Math.round(TypedValue.applyDimension(
                TypedValue.COMPLEX_UNIT_DIP, value, getResources().getDisplayMetrics()
        ));
    }

    private void loadLocalizedCaptions() {
        try (InputStream is = getAssets().open(CAPTIONS_ASSET)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while ((n = is.read(buf)) != -1) {
                out.write(buf, 0, n);
            }
            JSONObject all = new JSONObject(new String(out.toByteArray(), StandardCharsets.UTF_8));
            String tag = Locale.getDefault().toLanguageTag();
            String lang = Locale.getDefault().getLanguage().toLowerCase(Locale.ROOT);

            JSONObject selected = all.optJSONObject(tag);
            if (selected == null) {
                Iterator<String> keys = all.keys();
                while (keys.hasNext()) {
                    String k = keys.next();
                    if (k.toLowerCase(Locale.ROOT).startsWith(lang + "-") || k.equalsIgnoreCase(lang)) {
                        selected = all.optJSONObject(k);
                        break;
                    }
                }
            }
            if (selected == null) {
                selected = all.optJSONObject("en-US");
            }
            if (selected != null) {
                scenesJson = selected.optJSONArray("scenes");
                titleCardJson = selected.optJSONObject("title_card");
                skipLabel = selected.optString("skip", skipLabel);
            }
        } catch (Exception ignored) {
            // Leave overlays empty if captions cannot be read; video still plays cleanly
        }
    }

    private GradientDrawable pillBackground(float strokeWidthDp, int strokeColor) {
        GradientDrawable gd = new GradientDrawable();
        gd.setShape(GradientDrawable.RECTANGLE);
        gd.setCornerRadius(dp(999));
        gd.setColor(MIDNIGHT_PANEL);
        gd.setStroke(dp(strokeWidthDp), strokeColor);
        return gd;
    }

    private void applyFocusStyle(final TextView view, final float baseStrokeDp, final int baseStrokeColor) {
        view.setFocusable(true);
        view.setOnFocusChangeListener(new View.OnFocusChangeListener() {
            @Override
            public void onFocusChange(View v, boolean hasFocus) {
                if (hasFocus) {
                    view.setBackground(pillBackground(baseStrokeDp + 1.5f, EMERALD_GLOW));
                } else {
                    view.setBackground(pillBackground(baseStrokeDp, baseStrokeColor));
                }
            }
        });
    }

    private void applySafeMargins(int leftInset, int topInset, int rightInset, int bottomInset) {
        DisplayMetrics dm = getResources().getDisplayMetrics();
        int tvPadX = isTv ? Math.round(dm.widthPixels * 0.05f) : 0;
        int tvPadY = isTv ? Math.round(dm.heightPixels * 0.05f) : 0;
        int safeLeft = Math.max(leftInset, tvPadX);
        int safeTop = Math.max(topInset, tvPadY);
        int safeRight = Math.max(rightInset, tvPadX);
        int safeBottom = Math.max(bottomInset, tvPadY);

        FrameLayout.LayoutParams eyeLp = (FrameLayout.LayoutParams) eyebrowView.getLayoutParams();
        eyeLp.topMargin = safeTop + dp(76);
        eyeLp.leftMargin = safeLeft + dp(16);
        eyeLp.rightMargin = safeRight + dp(16);
        eyebrowView.setLayoutParams(eyeLp);

        FrameLayout.LayoutParams capLp = (FrameLayout.LayoutParams) captionBox.getLayoutParams();
        capLp.bottomMargin = safeBottom + dp(48);
        capLp.leftMargin = safeLeft;
        capLp.rightMargin = safeRight;
        captionBox.setLayoutParams(capLp);

        FrameLayout.LayoutParams ttLp = (FrameLayout.LayoutParams) titleTopBox.getLayoutParams();
        ttLp.topMargin = safeTop + dp(82);
        ttLp.leftMargin = safeLeft + dp(16);
        ttLp.rightMargin = safeRight + dp(16);
        titleTopBox.setLayoutParams(ttLp);

        FrameLayout.LayoutParams tbLp = (FrameLayout.LayoutParams) titleBottomBox.getLayoutParams();
        tbLp.bottomMargin = safeBottom + dp(52);
        tbLp.leftMargin = safeLeft + dp(16);
        tbLp.rightMargin = safeRight + dp(16);
        titleBottomBox.setLayoutParams(tbLp);

        FrameLayout.LayoutParams skipLp = (FrameLayout.LayoutParams) skipView.getLayoutParams();
        skipLp.topMargin = safeTop + dp(24);
        skipLp.rightMargin = safeRight + dp(16);
        skipView.setLayoutParams(skipLp);
    }

    private void buildLayout() {
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(MIDNIGHT_BG);

        textureView = new TextureView(this);
        root.addView(textureView, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT
        ));

        // Top & bottom soft gradient scrims for legible localized text
        View topScrim = new View(this);
        topScrim.setBackground(new GradientDrawable(
                GradientDrawable.Orientation.TOP_BOTTOM,
                new int[]{Color.argb(205, 11, 17, 36), Color.TRANSPARENT}
        ));
        root.addView(topScrim, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, dp(200), Gravity.TOP
        ));

        View botScrim = new View(this);
        botScrim.setBackground(new GradientDrawable(
                GradientDrawable.Orientation.BOTTOM_TOP,
                new int[]{Color.argb(220, 11, 17, 36), Color.TRANSPARENT}
        ));
        root.addView(botScrim, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, dp(210), Gravity.BOTTOM
        ));

        // Scene eyebrow pill
        eyebrowView = new TextView(this);
        eyebrowView.setTextColor(CHAMPAGNE_GOLD);
        eyebrowView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        eyebrowView.setTypeface(Typeface.DEFAULT_BOLD);
        eyebrowView.setPadding(dp(18), dp(7), dp(18), dp(7));
        eyebrowView.setBackground(pillBackground(1.5f, Color.argb(215, 255, 212, 102)));
        eyebrowView.setAlpha(0f);
        eyebrowView.setGravity(Gravity.CENTER);
        root.addView(eyebrowView, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP | Gravity.CENTER_HORIZONTAL
        ));

        // Scene subtitle lines
        captionBox = new LinearLayout(this);
        captionBox.setOrientation(LinearLayout.VERTICAL);
        captionBox.setGravity(Gravity.CENTER_HORIZONTAL);
        captionBox.setAlpha(0f);
        captionBox.setPadding(dp(20), 0, dp(20), 0);

        line1View = new TextView(this);
        line1View.setTextColor(FROST_WHITE);
        line1View.setTextSize(TypedValue.COMPLEX_UNIT_SP, 19);
        line1View.setTypeface(Typeface.DEFAULT_BOLD);
        line1View.setGravity(Gravity.CENTER);
        line1View.setShadowLayer(8f, 0f, 3f, Color.argb(230, 4, 8, 20));
        captionBox.addView(line1View);

        line2View = new TextView(this);
        line2View.setTextColor(CHAMPAGNE_SOFT);
        line2View.setTextSize(TypedValue.COMPLEX_UNIT_SP, 19);
        line2View.setTypeface(Typeface.DEFAULT_BOLD);
        line2View.setGravity(Gravity.CENTER);
        line2View.setShadowLayer(8f, 0f, 3f, Color.argb(230, 4, 8, 20));
        captionBox.addView(line2View);

        View rule = new View(this);
        rule.setBackgroundColor(Color.argb(175, 255, 212, 102));
        LinearLayout.LayoutParams ruleLp = new LinearLayout.LayoutParams(dp(84), dp(2));
        ruleLp.topMargin = dp(12);
        captionBox.addView(rule, ruleLp);

        root.addView(captionBox, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL
        ));

        // Title card top lockup
        titleTopBox = new LinearLayout(this);
        titleTopBox.setOrientation(LinearLayout.VERTICAL);
        titleTopBox.setGravity(Gravity.CENTER_HORIZONTAL);
        titleTopBox.setAlpha(0f);

        TextView tcEye = new TextView(this);
        tcEye.setTextColor(CHAMPAGNE_GOLD);
        tcEye.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        tcEye.setTypeface(Typeface.DEFAULT_BOLD);
        tcEye.setGravity(Gravity.CENTER);
        tcEye.setShadowLayer(8f, 0f, 2f, Color.argb(220, 4, 8, 20));
        titleTopBox.addView(tcEye);

        TextView tcTitle = new TextView(this);
        tcTitle.setTextColor(EMERALD_TITLE);
        tcTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 44);
        tcTitle.setTypeface(Typeface.DEFAULT_BOLD);
        tcTitle.setGravity(Gravity.CENTER);
        tcTitle.setShadowLayer(22f, 0f, 2f, EMERALD_GLOW);
        titleTopBox.addView(tcTitle);

        root.addView(titleTopBox, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP | Gravity.CENTER_HORIZONTAL
        ));

        // Title card bottom lockup (tagline + CTA button)
        titleBottomBox = new LinearLayout(this);
        titleBottomBox.setOrientation(LinearLayout.VERTICAL);
        titleBottomBox.setGravity(Gravity.CENTER_HORIZONTAL);
        titleBottomBox.setAlpha(0f);

        TextView tcTag = new TextView(this);
        tcTag.setTextColor(FROST_WHITE);
        tcTag.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        tcTag.setTypeface(Typeface.DEFAULT_BOLD);
        tcTag.setGravity(Gravity.CENTER);
        tcTag.setShadowLayer(8f, 0f, 2f, Color.argb(220, 4, 8, 20));
        LinearLayout.LayoutParams tagLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT
        );
        tagLp.bottomMargin = dp(16);
        titleBottomBox.addView(tcTag, tagLp);

        ctaView = new TextView(this);
        ctaView.setTextColor(CHAMPAGNE_GOLD);
        ctaView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        ctaView.setTypeface(Typeface.DEFAULT_BOLD);
        ctaView.setPadding(dp(28), dp(12), dp(28), dp(12));
        ctaView.setBackground(pillBackground(2f, CHAMPAGNE_GOLD));
        ctaView.setAlpha(0f);
        ctaView.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                launchMainActivity();
            }
        });
        applyFocusStyle(ctaView, 2f, CHAMPAGNE_GOLD);
        titleBottomBox.addView(ctaView);

        root.addView(titleBottomBox, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL
        ));

        if (titleCardJson != null) {
            tcEye.setText("★ " + titleCardJson.optString("eyebrow", "") + " ★");
            tcTitle.setText(titleCardJson.optString("title", ""));
            tcTag.setText(titleCardJson.optString("tagline", ""));
            ctaView.setText("▶ " + titleCardJson.optString("cta", ""));
        }

        // Top-right Skip pill
        skipView = new TextView(this);
        skipView.setText(skipLabel);
        skipView.setTextColor(CHAMPAGNE_GOLD);
        skipView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        skipView.setTypeface(Typeface.DEFAULT_BOLD);
        skipView.setPadding(dp(16), dp(7), dp(16), dp(7));
        int skipStroke = Color.argb(195, 255, 212, 102);
        skipView.setBackground(pillBackground(1.5f, skipStroke));
        skipView.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                launchMainActivity();
            }
        });
        applyFocusStyle(skipView, 1.5f, skipStroke);
        root.addView(skipView, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP | Gravity.END
        ));

        applySafeMargins(0, 0, 0, 0);
        if (Build.VERSION.SDK_INT >= 28) {
            root.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
                @Override
                public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                    int[] cutout = Api28Cutout.getCutoutInsets(insets);
                    applySafeMargins(cutout[0], cutout[1], cutout[2], cutout[3]);
                    return insets;
                }
            });
        }

        setContentView(root);
    }

    private void updateVideoTransform(int viewW, int viewH) {
        if (viewW <= 0 || viewH <= 0 || videoWidth <= 0 || videoHeight <= 0) {
            return;
        }
        float scaleX = (float) viewW / videoWidth;
        float scaleY = (float) viewH / videoHeight;
        // Fill portrait phones cleanly; fit proportionally inside landscape / TV screens
        float scale = (viewH >= viewW) ? Math.max(scaleX, scaleY) : Math.min(scaleX, scaleY);
        float scaledW = videoWidth * scale;
        float scaledH = videoHeight * scale;
        Matrix m = new Matrix();
        m.setScale(scaledW / viewW, scaledH / viewH);
        m.postTranslate((viewW - scaledW) * 0.5f, (viewH - scaledH) * 0.5f);
        textureView.setTransform(m);
    }

    private void updateOverlays() {
        if (mediaPlayer == null) {
            return;
        }
        double t;
        try {
            t = mediaPlayer.getCurrentPosition() / 1000.0;
        } catch (IllegalStateException e) {
            return;
        }

        if (scenesJson != null) {
            int matched = -1;
            for (int i = 0; i < scenesJson.length(); i++) {
                JSONObject sc = scenesJson.optJSONObject(i);
                if (sc != null && t >= sc.optDouble("start") && t <= sc.optDouble("end")) {
                    matched = i;
                    break;
                }
            }
            if (matched != activeSceneIdx) {
                activeSceneIdx = matched;
                if (matched >= 0) {
                    JSONObject sc = scenesJson.optJSONObject(matched);
                    eyebrowView.setText(sc.optString("eyebrow", ""));
                    line1View.setText(sc.optString("line1", ""));
                    line2View.setText(sc.optString("line2", ""));
                }
            }
            float targetAlpha = matched >= 0 ? 1f : 0f;
            if (eyebrowView.getAlpha() != targetAlpha) {
                eyebrowView.animate().alpha(targetAlpha).setDuration(350).start();
                captionBox.animate().alpha(targetAlpha).setDuration(350).start();
            }
        }

        if (titleCardJson != null) {
            double start = titleCardJson.optDouble("start", 25.1);
            double end = titleCardJson.optDouble("end", 31.8);
            double ctaStart = titleCardJson.optDouble("cta_start", 26.2);
            float showTitle = (t >= start && t <= end) ? 1f : 0f;
            float showCta = (t >= ctaStart && t <= end) ? 1f : 0f;
            if (titleTopBox.getAlpha() != showTitle) {
                titleTopBox.animate().alpha(showTitle).setDuration(400).start();
                titleBottomBox.animate().alpha(showTitle).setDuration(400).start();
            }
            if (ctaView.getAlpha() != showCta) {
                ctaView.animate().alpha(showCta).setDuration(400).start();
            }
        }
    }

    @SuppressWarnings("deprecation")
    private void requestAudioFocus() {
        if (audioManager == null) {
            return;
        }
        if (Build.VERSION.SDK_INT >= 26) {
            audioFocusRequest = Api26Audio.requestFocus(audioManager, audioFocusListener);
        } else {
            audioManager.requestAudioFocus(
                    audioFocusListener, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN_TRANSIENT
            );
        }
    }

    @SuppressWarnings("deprecation")
    private void abandonAudioFocus() {
        if (audioManager == null) {
            return;
        }
        if (Build.VERSION.SDK_INT >= 26 && audioFocusRequest != null) {
            Api26Audio.abandonFocus(audioManager, audioFocusRequest);
            audioFocusRequest = null;
        } else if (Build.VERSION.SDK_INT < 26) {
            audioManager.abandonAudioFocus(audioFocusListener);
        }
    }

    private void startPlayback(SurfaceTexture surfaceTexture) {
        releasePlayer();
        try {
            afd = getAssets().openFd(VIDEO_ASSET);
            videoSurface = new Surface(surfaceTexture);
            mediaPlayer = new MediaPlayer();
            mediaPlayer.setSurface(videoSurface);
            mediaPlayer.setDataSource(afd.getFileDescriptor(), afd.getStartOffset(), afd.getLength());
            mediaPlayer.setOnVideoSizeChangedListener(new MediaPlayer.OnVideoSizeChangedListener() {
                @Override
                public void onVideoSizeChanged(MediaPlayer mp, int width, int height) {
                    videoWidth = width;
                    videoHeight = height;
                    updateVideoTransform(textureView.getWidth(), textureView.getHeight());
                }
            });
            mediaPlayer.setOnPreparedListener(new MediaPlayer.OnPreparedListener() {
                @Override
                public void onPrepared(MediaPlayer mp) {
                    if (launchedGame || exiting) {
                        return;
                    }
                    if (resumePositionMs > 0) {
                        mp.seekTo(resumePositionMs);
                    }
                    requestAudioFocus();
                    mp.start();
                    uiHandler.post(tickRunnable);
                }
            });
            mediaPlayer.setOnCompletionListener(new MediaPlayer.OnCompletionListener() {
                @Override
                public void onCompletion(MediaPlayer mp) {
                    launchMainActivity();
                }
            });
            mediaPlayer.setOnErrorListener(new MediaPlayer.OnErrorListener() {
                @Override
                public boolean onError(MediaPlayer mp, int what, int extra) {
                    launchMainActivity();
                    return true;
                }
            });
            mediaPlayer.prepareAsync();
        } catch (Exception e) {
            launchMainActivity();
        }
    }

    private void releasePlayer() {
        uiHandler.removeCallbacks(tickRunnable);
        if (mediaPlayer != null) {
            try {
                if (mediaPlayer.isPlaying()) {
                    resumePositionMs = mediaPlayer.getCurrentPosition();
                }
                mediaPlayer.release();
            } catch (Exception ignored) {
            }
            mediaPlayer = null;
        }
        abandonAudioFocus();
        if (videoSurface != null) {
            videoSurface.release();
            videoSurface = null;
        }
        if (afd != null) {
            try {
                afd.close();
            } catch (Exception ignored) {
            }
            afd = null;
        }
    }

    @SuppressWarnings("deprecation")
    private void launchMainActivity() {
        if (launchedGame || exiting) {
            return;
        }
        launchedGame = true;
        releasePlayer();
        Intent intent = new Intent(this, MainActivity.class);
        startActivity(intent);
        if (Build.VERSION.SDK_INT >= 34) {
            Api34Transition.applyFade(this);
        } else {
            overridePendingTransition(android.R.anim.fade_in, android.R.anim.fade_out);
        }
        finish();
    }

    private void exitApp() {
        if (launchedGame || exiting) {
            return;
        }
        exiting = true;
        releasePlayer();
        finish();
    }

    @Override
    public void onSurfaceTextureAvailable(SurfaceTexture surface, int width, int height) {
        updateVideoTransform(width, height);
        startPlayback(surface);
    }

    @Override
    public void onSurfaceTextureSizeChanged(SurfaceTexture surface, int width, int height) {
        updateVideoTransform(width, height);
    }

    @Override
    public boolean onSurfaceTextureDestroyed(SurfaceTexture surface) {
        releasePlayer();
        return true;
    }

    @Override
    public void onSurfaceTextureUpdated(SurfaceTexture surface) {
        // No-op
    }

    @Override
    protected void onPause() {
        super.onPause();
        releasePlayer();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (!launchedGame && !exiting && textureView != null && textureView.isAvailable()) {
            startPlayback(textureView.getSurfaceTexture());
        }
    }

    @Override
    protected void onDestroy() {
        if (Build.VERSION.SDK_INT >= 33 && backCallbackHandle != null) {
            Api33Back.unregister(this, backCallbackHandle);
            backCallbackHandle = null;
        }
        releasePlayer();
        super.onDestroy();
    }

    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_BACK
                || keyCode == KeyEvent.KEYCODE_ESCAPE
                || keyCode == KeyEvent.KEYCODE_BUTTON_B) {
            exitApp();
            return true;
        }
        if (keyCode == KeyEvent.KEYCODE_DPAD_CENTER
                || keyCode == KeyEvent.KEYCODE_ENTER
                || keyCode == KeyEvent.KEYCODE_SPACE
                || keyCode == KeyEvent.KEYCODE_BUTTON_A
                || keyCode == KeyEvent.KEYCODE_BUTTON_START) {
            launchMainActivity();
            return true;
        }
        return super.onKeyDown(keyCode, event);
    }
}
