package fr.ringracers;

import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.res.Configuration;
import android.graphics.Matrix;
import android.graphics.Point;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.system.ErrnoException;
import android.system.Os;
import android.view.MotionEvent;
import android.view.WindowManager;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;
import com.google.androidgamesdk.GameActivity;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

/** Ouvre le jeu (bibliothèque Rust « ring_racers ») en plein écran. */
public class MainActivity extends GameActivity {
    /** Petit côté de l'image calculée : l'écran l'agrandit (gros gain de fluidité). */
    private static final int HAUTEUR = 720;
    private int hauteur = HAUTEUR;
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
        for (String part : env == null ? new String[0] : env.split(";")) {
            String[] kv = part.split("=", 2);
            if (kv.length < 2) continue;
            if (kv[0].equals("HAUTEUR")) hauteur = Integer.parseInt(kv[1]);
            if (kv[0].equals("TOURNE")) tourne(Integer.parseInt(kv[1]), true);
            try {
                Os.setenv(kv[0], kv[1], true);
            } catch (ErrnoException e) {
                throw new RuntimeException(e);
            }
        }
        super.onCreate(state);
        cadre(getResources().getConfiguration());
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        fullscreen();
    }

    /** Le joueur vient-il de demander à partager un rapport de plantage ? (src/crash.rs) */
    private static native boolean partage();

    private final Handler attente = new Handler(Looper.getMainLooper());
    private final Runnable partager = new Runnable() {
        @Override
        public void run() {
            if (partage()) ouvrePartage();
            attente.postDelayed(this, 500);
        }
    };

    /** La feuille de partage d'Android, avec le texte du rapport : le joueur choisit à qui. */
    private void ouvrePartage() {
        File texte = new File(getFilesDir(), "saves/plantages/partage.txt");
        try (FileInputStream in = new FileInputStream(texte)) {
            byte[] lu = new byte[(int) Math.min(texte.length(), 100_000)];
            int n = in.read(lu);
            Intent envoi = new Intent(Intent.ACTION_SEND);
            envoi.setType("text/plain");
            envoi.putExtra(Intent.EXTRA_SUBJECT, "Ring Racers : rapport de plantage");
            envoi.putExtra(Intent.EXTRA_TEXT, new String(lu, 0, Math.max(n, 0), StandardCharsets.UTF_8));
            startActivity(Intent.createChooser(envoi, "Envoyer le rapport"));
        } catch (IOException | RuntimeException e) {
            android.util.Log.w("RingRacers", "Rapport non partagé", e);
        }
    }

    /** Dit au jeu si l'app est cachée : le son s'arrête, sinon il use la batterie (mobile.rs). */
    private static native void sommeil(boolean cachee);

    @Override
    protected void onStart() {
        super.onStart();
        sommeil(false);
        attente.post(partager);
    }

    @Override
    protected void onStop() {
        super.onStop();
        attente.removeCallbacks(partager);
        sommeil(true);
    }

    /**
     * « Quitter » dans le menu : le jeu s'arrête et sa fiche quitte aussi la liste des applis
     * récentes. Sinon il avait l'air de tourner encore.
     */
    @Override
    public void finish() {
        finishAndRemoveTask();
    }

    /**
     * Fenêtre fermée par Android ou par le joueur : le programme s'arrête avec elle. Le jeu ne
     * sait pas repartir dans un programme déjà utilisé : la fenêtre suivante se refermait aussitôt.
     */
    @Override
    protected void onDestroy() {
        // (avant super.onDestroy, qui attendrait le jeu pour toujours : écran noir)
        android.os.Process.killProcess(android.os.Process.myPid());
        super.onDestroy();
    }

    /** Taille de l'image, téléphone couché ou debout. */
    private void cadre(Configuration config) {
        Point ecran = new Point();
        getWindowManager().getDefaultDisplay().getRealSize(ecran);
        int petit = Math.min(ecran.x, ecran.y);
        int grand = Math.max(ecran.x, ecran.y);
        if (hauteur <= 0 || hauteur >= petit) return;
        echelle = hauteur / (float) petit;
        int large = Math.round(grand * echelle);
        boolean debout = config.orientation == Configuration.ORIENTATION_PORTRAIT;
        mSurfaceView.getHolder().setFixedSize(debout ? hauteur : large, debout ? large : hauteur);
    }

    /** Le téléphone vient d'être tourné : la partie continue dans l'autre sens. */
    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        cadre(config);
        fullscreen();
    }

    /** Version de mesure : tourne l'écran toute seule, toutes les « secondes ». */
    private void tourne(int secondes, boolean debout) {
        setRequestedOrientation(debout ? ActivityInfo.SCREEN_ORIENTATION_PORTRAIT : ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE);
        new Handler(Looper.getMainLooper()).postDelayed(() -> tourne(secondes, !debout), secondes * 1000L);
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
