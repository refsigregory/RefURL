package com.refurl.url;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.anyString;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.never;
import static org.mockito.Mockito.times;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

import java.util.Optional;

import com.refurl.common.ApiException;
import com.refurl.url.UrlDtos.CreateUrlRequest;
import com.refurl.url.UrlDtos.UpdateUrlRequest;

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.http.HttpStatus;
import org.springframework.test.util.ReflectionTestUtils;

class UrlServiceTest {

    private UrlRepository repository;
    private UrlService service;

    @BeforeEach
    void setUp() {
        repository = mock(UrlRepository.class);
        service = new UrlService(repository);
        when(repository.saveAndFlush(any(Url.class))).thenAnswer(call -> {
            Url url = call.getArgument(0);
            ReflectionTestUtils.setField(url, "id", 1L);
            return url;
        });
    }

    private static HttpStatus statusOf(Throwable e) {
        return ((ApiException) e).status();
    }

    @Test
    void createsALinkWithAGeneratedCode() {
        var created = service.create(7L, new CreateUrlRequest(" https://example.com ", " Docs ", null));

        assertThat(created.originalUrl()).isEqualTo("https://example.com");
        assertThat(created.title()).isEqualTo("Docs");
        assertThat(created.shortCode()).matches("[A-Za-z0-9]{6}");
    }

    @Test
    void rejectsUnsafeUrlsBeforeTouchingTheDatabase() {
        assertThatThrownBy(() -> service.create(null, new CreateUrlRequest("javascript:alert(1)", null, null)))
                .satisfies(e -> assertThat(statusOf(e)).isEqualTo(HttpStatus.UNPROCESSABLE_CONTENT));
        verify(repository, never()).saveAndFlush(any());
    }

    @Test
    void aTakenRequestedCodeIsAConflict() {
        when(repository.saveAndFlush(any(Url.class))).thenThrow(new DataIntegrityViolationException("dup"));

        assertThatThrownBy(() -> service.create(1L, new CreateUrlRequest("https://example.com", null, "taken")))
                .satisfies(e -> assertThat(statusOf(e)).isEqualTo(HttpStatus.CONFLICT));
        verify(repository, times(1)).saveAndFlush(any());
    }

    @Test
    void aCollidingGeneratedCodeIsRetried() {
        when(repository.saveAndFlush(any(Url.class)))
                .thenThrow(new DataIntegrityViolationException("dup"))
                .thenAnswer(call -> {
                    Url url = call.getArgument(0);
                    ReflectionTestUtils.setField(url, "id", 1L);
                    return url;
                });

        service.create(1L, new CreateUrlRequest("https://example.com", null, null));

        verify(repository, times(2)).saveAndFlush(any());
    }

    @Test
    void someoneElsesLinkIsNotFound() {
        when(repository.findByIdAndOwnerId(1L, 2L)).thenReturn(Optional.empty());

        assertThatThrownBy(() -> service.get(2L, 1L))
                .satisfies(e -> assertThat(statusOf(e)).isEqualTo(HttpStatus.NOT_FOUND));
        assertThatThrownBy(() -> service.update(2L, 1L, new UpdateUrlRequest(null, "x", null)))
                .satisfies(e -> assertThat(statusOf(e)).isEqualTo(HttpStatus.NOT_FOUND));
    }

    @Test
    void anEmptyUpdateIsInvalid() {
        assertThatThrownBy(() -> service.update(1L, 1L, new UpdateUrlRequest(null, null, null)))
                .satisfies(e -> assertThat(statusOf(e)).isEqualTo(HttpStatus.UNPROCESSABLE_CONTENT));
    }

    @Test
    void deletingAnotherUsersLinkIsNotFound() {
        when(repository.deleteByIdAndOwnerId(1L, 2L)).thenReturn(0L);

        assertThatThrownBy(() -> service.delete(2L, 1L))
                .satisfies(e -> assertThat(statusOf(e)).isEqualTo(HttpStatus.NOT_FOUND));
    }

    @Test
    void followingAnUnknownCodeIsNotFound() {
        when(repository.recordClick(anyString(), any())).thenReturn(0);

        assertThatThrownBy(() -> service.follow("nope"))
                .satisfies(e -> assertThat(statusOf(e)).isEqualTo(HttpStatus.NOT_FOUND));
    }

    @Test
    void aStoredUnsafeTargetIsNeverFollowed() {
        when(repository.recordClick(anyString(), any())).thenReturn(1);
        when(repository.findByShortCode("evil")).thenReturn(
                Optional.of(new Url(null, "javascript:alert(1)", "evil", null)));

        assertThatThrownBy(() -> service.follow("evil"))
                .satisfies(e -> assertThat(statusOf(e)).isEqualTo(HttpStatus.NOT_FOUND));
    }
}
