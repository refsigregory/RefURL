package com.refurl.auth;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

import org.springframework.security.crypto.argon2.Argon2PasswordEncoder;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;
import org.springframework.security.crypto.password.PasswordEncoder;

/**
 * Writes bcrypt, as the Go and Express backends do, and also verifies the
 * Argon2id hashes that the Rust, .NET, Flask and Laravel backends write into
 * the same users table. A user can then sign in through any backend.
 */
public final class SharedPasswordEncoder implements PasswordEncoder {

    /**
     * The parameters of a stored Argon2id hash. They are bounded far above
     * what any RefURL backend writes, so a tampered row cannot make one login
     * use gigabytes of memory or minutes of CPU.
     */
    private static final Pattern ARGON2ID =
            Pattern.compile("^\\$argon2id\\$v=19\\$m=(\\d{1,7}),t=(\\d{1,3}),p=(\\d{1,3})\\$[^$]+\\$[^$]+$");
    private static final int MAX_MEMORY_KIB = 256 * 1024;
    private static final int MAX_ITERATIONS = 10;
    private static final int MAX_PARALLELISM = 16;

    private final BCryptPasswordEncoder bcrypt;
    // The constructor arguments only shape new hashes, which this encoder
    // never writes; matches() reads the parameters from the stored hash.
    private final Argon2PasswordEncoder argon2 = Argon2PasswordEncoder.defaultsForSpringSecurity_v5_8();

    public SharedPasswordEncoder(int bcryptStrength) {
        this.bcrypt = new BCryptPasswordEncoder(bcryptStrength);
    }

    @Override
    public String encode(CharSequence rawPassword) {
        return bcrypt.encode(rawPassword);
    }

    @Override
    public boolean matches(CharSequence rawPassword, String encodedPassword) {
        if (rawPassword == null || encodedPassword == null) {
            return false;
        }
        if (encodedPassword.startsWith("$argon2")) {
            return withinBounds(encodedPassword) && argon2.matches(rawPassword, encodedPassword);
        }
        return bcrypt.matches(rawPassword, encodedPassword);
    }

    private static boolean withinBounds(String encoded) {
        Matcher m = ARGON2ID.matcher(encoded);
        if (!m.matches()) {
            return false;
        }
        int memory = Integer.parseInt(m.group(1));
        int iterations = Integer.parseInt(m.group(2));
        int parallelism = Integer.parseInt(m.group(3));
        return memory > 0 && memory <= MAX_MEMORY_KIB
                && iterations > 0 && iterations <= MAX_ITERATIONS
                && parallelism > 0 && parallelism <= MAX_PARALLELISM;
    }
}
