package com.refurl.common;

import static org.assertj.core.api.Assertions.assertThat;

import org.junit.jupiter.api.Test;
import org.springframework.http.HttpStatus;

class ErrorResponseTest {

    @Test
    void usesTheSharedEnvelope() {
        ErrorResponse body = ErrorResponse.of(HttpStatus.NOT_FOUND, "URL not found");

        assertThat(body.success()).isFalse();
        assertThat(body.message()).isEqualTo("URL not found");
        assertThat(body.error().message()).isEqualTo("URL not found");
        assertThat(body.error().code()).isEqualTo("not_found");
    }

    @Test
    void unknownStatusesAreInternalErrors() {
        assertThat(ErrorResponse.codeFor(HttpStatus.INTERNAL_SERVER_ERROR)).isEqualTo("internal_error");
        assertThat(ErrorResponse.codeFor(HttpStatus.UNPROCESSABLE_CONTENT)).isEqualTo("validation_error");
    }

    @Test
    void fieldNamesUseTheApiSpelling() {
        assertThat(Naming.snakeCase("originalUrl")).isEqualTo("original_url");
        assertThat(Naming.snakeCase("email")).isEqualTo("email");
    }
}
