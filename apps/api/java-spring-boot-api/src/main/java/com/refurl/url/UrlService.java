package com.refurl.url;

import java.time.LocalDateTime;
import java.time.ZoneOffset;
import java.util.ArrayList;
import java.util.List;

import com.refurl.common.ApiException;
import com.refurl.common.ErrorResponse.FieldError;
import com.refurl.url.UrlDtos.CreateUrlRequest;
import com.refurl.url.UrlDtos.UpdateUrlRequest;
import com.refurl.url.UrlDtos.UrlResponse;

import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/**
 * The rules for short links. Every owner-scoped operation takes the owner,
 * and a link that belongs to someone else is reported as not found, so ids
 * cannot be probed.
 */
@Service
public class UrlService {

    static final String NOT_FOUND = "URL not found";
    static final String CODE_TAKEN = "This short code is already taken";
    private static final int TITLE_MAX_LENGTH = 255;
    private static final int GENERATE_ATTEMPTS = 5;

    private final UrlRepository urls;

    public UrlService(UrlRepository urls) {
        this.urls = urls;
    }

    /** Creates a link; {@code ownerId} is null for a link made without signing in. */
    public UrlResponse create(Long ownerId, CreateUrlRequest request) {
        List<FieldError> errors = new ArrayList<>();
        String originalUrl = trim(request.originalUrl());
        RedirectUrls.problem(originalUrl).ifPresent(p -> errors.add(new FieldError("original_url", p)));
        String title = normaliseTitle(request.title(), errors);
        String requested = emptyToNull(trim(request.shortCode()));
        if (requested != null) {
            ShortCodes.problem(requested).ifPresent(p -> errors.add(new FieldError("short_code", p)));
        }
        if (!errors.isEmpty()) {
            throw ApiException.invalid(errors);
        }

        // A requested code is tried once: taken means taken. A generated one
        // is retried, because a collision is just bad luck. The unique index
        // decides, so two concurrent requests cannot both get one code.
        for (int attempt = 1; ; attempt++) {
            String code = requested != null ? requested : ShortCodes.generate();
            try {
                return UrlResponse.from(urls.saveAndFlush(new Url(ownerId, originalUrl, code, title)));
            } catch (DataIntegrityViolationException e) {
                if (requested != null) {
                    throw ApiException.conflict(CODE_TAKEN);
                }
                if (attempt >= GENERATE_ATTEMPTS) {
                    throw new IllegalStateException("No free short code after " + attempt + " attempts", e);
                }
            }
        }
    }

    @Transactional(readOnly = true)
    public List<UrlResponse> list(long ownerId) {
        return urls.findAllByOwnerIdOrderByCreatedAtDescIdDesc(ownerId).stream()
                .map(UrlResponse::from)
                .toList();
    }

    @Transactional(readOnly = true)
    public UrlResponse get(long ownerId, long id) {
        return UrlResponse.from(owned(ownerId, id));
    }

    public UrlResponse update(long ownerId, long id, UpdateUrlRequest request) {
        List<FieldError> errors = new ArrayList<>();
        String originalUrl = trim(request.originalUrl());
        if (originalUrl != null) {
            RedirectUrls.problem(originalUrl).ifPresent(p -> errors.add(new FieldError("original_url", p)));
        }
        String shortCode = trim(request.shortCode());
        if (shortCode != null) {
            ShortCodes.problem(shortCode).ifPresent(p -> errors.add(new FieldError("short_code", p)));
        }
        String title = normaliseTitle(request.title(), errors);
        if (originalUrl == null && shortCode == null && request.title() == null) {
            errors.add(new FieldError("body", "must change original_url, title or short_code"));
        }
        if (!errors.isEmpty()) {
            throw ApiException.invalid(errors);
        }

        Url url = owned(ownerId, id);
        if (shortCode != null && urls.existsByShortCodeAndIdNot(shortCode, id)) {
            throw ApiException.conflict(CODE_TAKEN);
        }
        if (originalUrl != null) {
            url.setOriginalUrl(originalUrl);
        }
        if (request.title() != null) {
            url.setTitle(title);
        }
        if (shortCode != null) {
            url.setShortCode(shortCode);
        }

        try {
            return UrlResponse.from(urls.saveAndFlush(url));
        } catch (DataIntegrityViolationException e) {
            throw ApiException.conflict(CODE_TAKEN);
        }
    }

    @Transactional
    public void delete(long ownerId, long id) {
        if (urls.deleteByIdAndOwnerId(id, ownerId) == 0) {
            throw ApiException.notFound(NOT_FOUND);
        }
    }

    /**
     * Counts a click and returns the link to redirect to. Rows written by a
     * seed or another backend have not been through these rules, so the
     * target is checked again on the way out.
     */
    @Transactional
    public UrlResponse follow(String shortCode) {
        if (urls.recordClick(shortCode, LocalDateTime.now(ZoneOffset.UTC)) == 0) {
            throw ApiException.notFound(NOT_FOUND);
        }
        Url url = urls.findByShortCode(shortCode).orElseThrow(() -> ApiException.notFound(NOT_FOUND));
        if (!RedirectUrls.isSafe(url.getOriginalUrl())) {
            throw ApiException.notFound(NOT_FOUND);
        }
        return UrlResponse.from(url);
    }

    private Url owned(long ownerId, long id) {
        return urls.findByIdAndOwnerId(id, ownerId).orElseThrow(() -> ApiException.notFound(NOT_FOUND));
    }

    private static String normaliseTitle(String title, List<FieldError> errors) {
        String trimmed = emptyToNull(trim(title));
        if (trimmed != null && trimmed.codePointCount(0, trimmed.length()) > TITLE_MAX_LENGTH) {
            errors.add(new FieldError("title", "must be at most " + TITLE_MAX_LENGTH + " characters long"));
        }
        return trimmed;
    }

    private static String trim(String value) {
        return value == null ? null : value.strip();
    }

    private static String emptyToNull(String value) {
        return value == null || value.isEmpty() ? null : value;
    }
}
