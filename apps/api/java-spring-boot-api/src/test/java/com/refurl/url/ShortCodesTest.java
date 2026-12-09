package com.refurl.url;

import static org.assertj.core.api.Assertions.assertThat;

import java.util.HashSet;
import java.util.Set;

import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class ShortCodesTest {

    @Test
    void generatesUnpredictableAlphanumericCodes() {
        Set<String> seen = new HashSet<>();
        for (int i = 0; i < 200; i++) {
            String code = ShortCodes.generate();
            assertThat(code).matches("[A-Za-z0-9]{6}");
            seen.add(code);
        }
        assertThat(seen).hasSizeGreaterThan(195);
    }

    @ParameterizedTest
    @ValueSource(strings = {"abcd", "A_b-9", "abcdefghij"})
    void acceptsValidCodes(String code) {
        assertThat(ShortCodes.problem(code)).isEmpty();
    }

    @ParameterizedTest
    @ValueSource(strings = {"abc", "abcdefghijk", "has space", "slash/", "ümlaut"})
    void rejectsInvalidCodes(String code) {
        assertThat(ShortCodes.problem(code)).isPresent();
    }
}
