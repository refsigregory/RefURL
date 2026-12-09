package com.refurl.url;

import java.security.SecureRandom;
import java.util.Optional;
import java.util.regex.Pattern;

/** Generates and checks short codes. */
public final class ShortCodes {

    public static final int GENERATED_LENGTH = 6;
    public static final int MIN_LENGTH = 4;
    public static final int MAX_LENGTH = 10;

    private static final String ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    private static final Pattern ALLOWED = Pattern.compile("^[A-Za-z0-9_-]+$");
    private static final SecureRandom RANDOM = new SecureRandom();

    private ShortCodes() {
    }

    /** A random code from a CSPRNG, so codes cannot be predicted from one another. */
    public static String generate() {
        StringBuilder code = new StringBuilder(GENERATED_LENGTH);
        for (int i = 0; i < GENERATED_LENGTH; i++) {
            code.append(ALPHABET.charAt(RANDOM.nextInt(ALPHABET.length())));
        }
        return code.toString();
    }

    /** Why a requested code is not allowed, or empty when it is. */
    public static Optional<String> problem(String code) {
        if (code.length() < MIN_LENGTH || code.length() > MAX_LENGTH) {
            return Optional.of("must be between " + MIN_LENGTH + " and " + MAX_LENGTH + " characters long");
        }
        if (!ALLOWED.matcher(code).matches()) {
            return Optional.of("may only contain letters, digits, '-' and '_'");
        }
        return Optional.empty();
    }
}
