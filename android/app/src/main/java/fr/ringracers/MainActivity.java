package fr.ringracers;

import android.graphics.Matrix;
import android.graphics.Point;
import android.os.Bundle;
import android.system.ErrnoException;
import android.system.Os;
import android.view.MotionEvent;
import android.view.WindowManager;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;
import com.google.androidgamesdk.GameActivity;

/** Ouvre le jeu (bibliothèque Rust « ring_racers ») en plein écran. */
public class MainActivity extends GameActivity {
    /** Hauteur de l'image calculée : l'écran l'agrandit (gros gain de fluidité). */
    private static final int HAUTEUR = 720;
    /** Points de l'image par point de l'écran. */
    private float echelle = 1f;

    static {
        System.loadLibrary("c++_shared");
        System.loadLibrary("ring_racers");
    }

    @Override
    protected void onCreate(Bundle state) {
        // version de mesure : options données par le PC (--es env "NOM=valeur;NOM=valeur")
        String env = getPackageName().endsWith(".banc") ? getIntent().getStringExtra("env") : null;
        int hauteur = HAUTEUR;
        for (String part : env == null ? new String[0] : env.split(";")) {
            String[] kv = part.split("=", 2);
            if (kv.length < 2) continue;
            if (kv[0].equals("HAUTEUR")) hauteur = Integer.parseInt(kv[1]);
            try {
                Os.setenv(kv[0], kv[1], true);
            } catch (ErrnoException e) {
                throw new RuntimeException(e);
            }
        }
        super.onCreate(state);
        Point ecran = new Point();
        getWindowManager().getDefaultDisplay().getRealSize(ecran);
        int petit = Math.min(ecran.x, ecran.y);
        int grand = Math.max(ecran.x, ecran.y);
        if (hauteur > 0 && hauteur < petit) {
            echelle = hauteur / (float) petit;
            mSurfaceView.getHolder().setFixedSize(Math.round(grand * echelle), hauteur);
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        fullscreen();
    }

    /** Les doigts sont donnés en points de l'écran : on les remet à l'échelle de l'image. */
    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        if (echelle != 1f) {
            Matrix m = new Matrix();
            m.setScale(echelle, echelle);
            event.transform(m);
        }
        return super.dispatchTouchEvent(event);
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            fullscreen();
        }
    }

    /** Cache les barres du haut et du bas (un glissement les fait revenir). */
    private void fullscreen() {
        WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        WindowInsetsControllerCompat bars =
                WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
        bars.setSystemBarsBehavior(WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
        bars.hide(WindowInsetsCompat.Type.systemBars());
    }
}
