package com.refurl.auth;

import java.util.Locale;
import java.util.Optional;

import com.refurl.auth.AuthDtos.AuthResponse;
import com.refurl.auth.AuthDtos.LoginRequest;
import com.refurl.auth.AuthDtos.RegisterRequest;
import com.refurl.auth.AuthDtos.UserProfile;
import com.refurl.common.ApiException;
import com.refurl.user.User;
import com.refurl.user.UserRepository;

import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.stereotype.Service;

@Service
public class AuthService {

    static final String INVALID_CREDENTIALS = "Invalid email or password";

    private final UserRepository users;
    private final PasswordEncoder passwords;
    private final JwtService jwt;
    /**
     * Compared against when the email is unknown, so a sign-in takes as long
     * whether or not the account exists.
     */
    private final String decoyHash;

    public AuthService(UserRepository users, PasswordEncoder passwords, JwtService jwt) {
        this.users = users;
        this.passwords = passwords;
        this.jwt = jwt;
        this.decoyHash = passwords.encode("decoy-password-for-timing");
    }

    public AuthResponse register(RegisterRequest request) {
        String email = normaliseEmail(request.email());
        User user = new User(email, passwords.encode(request.password()), request.name().strip());
        try {
            // The unique index on email decides, so two concurrent sign-ups
            // for one address cannot both succeed.
            user = users.saveAndFlush(user);
        } catch (DataIntegrityViolationException e) {
            throw ApiException.conflict("An account with this email already exists");
        }
        return respond(user);
    }

    public AuthResponse login(LoginRequest request) {
        Optional<User> found = users.findByEmail(normaliseEmail(request.email()));
        if (found.isEmpty()) {
            passwords.matches(request.password(), decoyHash);
            throw ApiException.unauthorized(INVALID_CREDENTIALS);
        }
        User user = found.get();
        if (!passwords.matches(request.password(), user.getPasswordHash())) {
            throw ApiException.unauthorized(INVALID_CREDENTIALS);
        }
        return respond(user);
    }

    private AuthResponse respond(User user) {
        return new AuthResponse(new UserProfile(user.getId(), user.getName(), user.getEmail()), jwt.issue(user.getId()));
    }

    /** {@code Ada@Example.com } and {@code ada@example.com} are one account. */
    static String normaliseEmail(String email) {
        return email.strip().toLowerCase(Locale.ROOT);
    }
}
