package com.refurl.common;

/** Field names as the API spells them. */
final class Naming {

    private Naming() {
    }

    /** {@code originalUrl} to {@code original_url}. */
    static String snakeCase(String camelCase) {
        return camelCase.replaceAll("([a-z0-9])([A-Z])", "$1_$2").toLowerCase(java.util.Locale.ROOT);
    }
}
