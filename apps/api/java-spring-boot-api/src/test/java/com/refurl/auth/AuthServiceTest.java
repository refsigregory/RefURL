package com.refurl.auth;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.when;

import java.time.Duration;
import java.util.List;
import java.util.Optional;

import com.refurl.auth.AuthDtos.LoginRequest;
import com.refurl.auth.AuthDtos.RegisterRequest;
import com.refurl.common.ApiException;
import com.refurl.config.AppProperties;
import com.refurl.user.User;
import com.refurl.user.UserRepository;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.http.HttpStatus;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;
import org.springframework.test.util.ReflectionTestUtils;

class AuthServiceTest {

    private final BCryptPasswordEncoder passwords = new BCryptPasswordEncoder(4);
    private UserRepository users;
    private AuthService auth;

    @BeforeEach
    void setUp() {
        users = mock(UserRepository.class);
        JwtService jwt = new JwtService(new AppProperties("test",
                new AppProperties.Jwt("test-secret-test-secret-test-secret-1234", Duration.ofHours(1), "refurl"),
                List.of()));
        auth = new AuthService(users, passwords, jwt);
    }

    private User stored(String email, String password) {
        User user = new User(email, passwords.encode(password), "Ada");
        ReflectionTestUtils.setField(user, "id", 5L);
        return user;
    }

    @Test
    void registersWithANormalisedEmail() {
        when(users.saveAndFlush(any(User.class))).thenAnswer(call -> {
            User user = call.getArgument(0);
            ReflectionTestUtils.setField(user, "id", 5L);
            return user;
        });

        var result = auth.register(new RegisterRequest(" Ada ", " Ada@Example.COM ", "long-enough"));

        assertThat(result.user().email()).isEqualTo("ada@example.com");
        assertThat(result.user().name()).isEqualTo("Ada");
        assertThat(result.token()).isNotBlank();
    }

    @Test
    void aTakenEmailIsAConflict() {
        when(users.saveAndFlush(any(User.class))).thenThrow(new DataIntegrityViolationException("dup"));

        assertThatThrownBy(() -> auth.register(new RegisterRequest("Ada", "ada@example.com", "long-enough")))
                .satisfies(e -> assertThat(((ApiException) e).status()).isEqualTo(HttpStatus.CONFLICT));
    }

    @Test
    void logsInWithTheRightPassword() {
        when(users.findByEmail("ada@example.com")).thenReturn(Optional.of(stored("ada@example.com", "long-enough")));

        assertThat(auth.login(new LoginRequest("ADA@example.com", "long-enough")).user().id()).isEqualTo(5L);
    }

    @Test
    void wrongPasswordAndUnknownEmailFailTheSameWay() {
        when(users.findByEmail("ada@example.com")).thenReturn(Optional.of(stored("ada@example.com", "long-enough")));
        when(users.findByEmail("ghost@example.com")).thenReturn(Optional.empty());

        Throwable wrong = org.assertj.core.api.Assertions.catchThrowable(
                () -> auth.login(new LoginRequest("ada@example.com", "wrong-password")));
        Throwable unknown = org.assertj.core.api.Assertions.catchThrowable(
                () -> auth.login(new LoginRequest("ghost@example.com", "long-enough")));

        assertThat(((ApiException) wrong).status()).isEqualTo(HttpStatus.UNAUTHORIZED);
        assertThat(((ApiException) unknown).status()).isEqualTo(HttpStatus.UNAUTHORIZED);
        assertThat(wrong).hasMessage(unknown.getMessage());
    }
}
