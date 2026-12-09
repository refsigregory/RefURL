package com.refurl.url;

import java.net.URI;
import java.net.URISyntaxException;
import java.util.Optional;

/** The rules a URL must meet before the service will redirect a browser to it. */
public final class RedirectUrls {

    public static final int MAX_LENGTH = 2048;

    private RedirectUrls() {
    }

    /**
     * Why {@code value} is not a safe redirect target, or empty when it is.
     * Only absolute http and https URLs with a host are accepted: a stored
     * {@code javascript:} or {@code data:} URL would turn a short link into an
     * XSS vector, and embedded credentials would be handed to whoever
     * follows it.
     */
    public static Optional<String> problem(String value) {
        if (value == null || value.isBlank()) {
            return Optional.of("must not be empty");
        }
        if (value.length() > MAX_LENGTH) {
            return Optional.of("must be at most " + MAX_LENGTH + " characters long");
        }
        if (value.chars().anyMatch(c -> Character.isWhitespace(c) || Character.isISOControl(c))) {
            return Optional.of("must not contain whitespace or control characters");
        }

        URI uri;
        try {
            uri = new URI(value);
        } catch (URISyntaxException e) {
            return Optional.of("must be an absolute URL");
        }
        if (!uri.isAbsolute()) {
            return Optional.of("must be an absolute URL");
        }
        String scheme = uri.getScheme().toLowerCase(java.util.Locale.ROOT);
        if (!scheme.equals("http") && !scheme.equals("https")) {
            return Optional.of("scheme \"" + scheme + "\" is not allowed, use http or https");
        }
        if (uri.getHost() == null || uri.getHost().isEmpty()) {
            return Optional.of("must include a host");
        }
        if (uri.getRawUserInfo() != null) {
            return Optional.of("must not embed credentials");
        }
        return Optional.empty();
    }

    public static boolean isSafe(String value) {
        return problem(value).isEmpty();
    }
}
