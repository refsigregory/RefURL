package com.refurl.auth;

import jakarta.validation.constraints.Email;
import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.NotNull;
import jakarta.validation.constraints.Size;

/** Request and response shapes of the auth endpoints. */
public final class AuthDtos {

    private AuthDtos() {
    }

    public record RegisterRequest(
            @NotBlank(message = "must not be empty") @Size(max = 255, message = "must be at most 255 characters long")
            String name,
            @NotBlank(message = "must not be empty") @Email(message = "must be a valid email address")
            @Size(max = 255, message = "must be at most 255 characters long")
            String email,
            @NotNull(message = "must not be empty")
            @Size(min = 8, max = 128, message = "must be between 8 and 128 characters long")
            String password) {
    }

    public record LoginRequest(
            @NotBlank(message = "must not be empty") String email,
            @NotNull(message = "must not be empty") String password) {
    }

    /** The public view of a user: never the password hash. */
    public record UserProfile(long id, String name, String email) {
    }

    public record AuthResponse(UserProfile user, String token) {
    }
}
