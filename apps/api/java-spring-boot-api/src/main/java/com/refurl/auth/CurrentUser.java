package com.refurl.auth;

import com.refurl.common.ApiException;

import org.springframework.security.core.Authentication;
import org.springframework.security.core.context.SecurityContextHolder;

/** The signed-in user of the current request, as set by {@link JwtAuthenticationFilter}. */
public final class CurrentUser {

    private CurrentUser() {
    }

    /** The user's id, or 401 when the request is anonymous. */
    public static long id() {
        Long id = idOrNull();
        if (id == null) {
            throw ApiException.unauthorized("Authentication required");
        }
        return id;
    }

    /** The user's id, or null when the request is anonymous. */
    public static Long idOrNull() {
        Authentication auth = SecurityContextHolder.getContext().getAuthentication();
        if (auth != null && auth.getPrincipal() instanceof Long id) {
            return id;
        }
        return null;
    }
}
