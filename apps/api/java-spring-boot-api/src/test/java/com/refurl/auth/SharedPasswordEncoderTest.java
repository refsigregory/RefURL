package com.refurl.auth;

import static org.assertj.core.api.Assertions.assertThat;

import org.junit.jupiter.api.Test;

class SharedPasswordEncoderTest {

    /** Written by argon2-cffi (the Flask backend) with m=19456, t=2, p=1. */
    private static final String ARGON2ID =
            "$argon2id$v=19$m=19456,t=2,p=1$ex1ORx/HRDr2Yt1mD9VhxA$lko0unEQFcYn4s8ZE9Ood2taUP5wapDFg2BjMG6wexc";
    private static final String PASSWORD = "Corr3ct-Horse-Battery!";

    private final SharedPasswordEncoder encoder = new SharedPasswordEncoder(4);

    @Test
    void writesAndReadsBcrypt() {
        String hash = encoder.encode(PASSWORD);

        assertThat(hash).startsWith("$2a$04$");
        assertThat(encoder.matches(PASSWORD, hash)).isTrue();
        assertThat(encoder.matches("wrong-password-123", hash)).isFalse();
    }

    @Test
    void readsArgon2idWrittenByOtherBackends() {
        assertThat(encoder.matches(PASSWORD, ARGON2ID)).isTrue();
        assertThat(encoder.matches("wrong-password-123", ARGON2ID)).isFalse();
    }

    @Test
    void refusesArgon2idWithOversizedOrMalformedParameters() {
        assertThat(encoder.matches(PASSWORD, ARGON2ID.replace("m=19456", "m=9999999"))).isFalse();
        assertThat(encoder.matches(PASSWORD, ARGON2ID.replace("t=2", "t=99"))).isFalse();
        assertThat(encoder.matches(PASSWORD, ARGON2ID.replace("$argon2id$", "$argon2i$"))).isFalse();
        assertThat(encoder.matches(PASSWORD, "$argon2id$v=19$m=19456,t=2,p=1$onlysalt")).isFalse();
    }
}
