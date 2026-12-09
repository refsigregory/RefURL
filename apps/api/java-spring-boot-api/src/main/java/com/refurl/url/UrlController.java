package com.refurl.url;

import java.util.List;

import com.refurl.auth.CurrentUser;
import com.refurl.common.ApiResponse;
import com.refurl.url.UrlDtos.CreateUrlRequest;
import com.refurl.url.UrlDtos.UpdateUrlRequest;
import com.refurl.url.UrlDtos.UrlResponse;

import org.springframework.http.CacheControl;
import org.springframework.http.HttpHeaders;
import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.DeleteMapping;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.PutMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.ResponseStatus;
import org.springframework.web.bind.annotation.RestController;

@RestController
@RequestMapping("/urls")
public class UrlController {

    private static final String CREATED = "URL created successfully";

    private final UrlService urls;

    public UrlController(UrlService urls) {
        this.urls = urls;
    }

    /** Public; attributed to the caller when a valid token is sent. */
    @PostMapping("/shorten")
    @ResponseStatus(HttpStatus.CREATED)
    public ApiResponse<UrlResponse> shorten(@RequestBody CreateUrlRequest request) {
        return ApiResponse.of(CREATED, urls.create(CurrentUser.idOrNull(), request));
    }

    @PostMapping
    @ResponseStatus(HttpStatus.CREATED)
    public ApiResponse<UrlResponse> create(@RequestBody CreateUrlRequest request) {
        return ApiResponse.of(CREATED, urls.create(CurrentUser.id(), request));
    }

    @GetMapping
    public ApiResponse<List<UrlResponse>> list() {
        return ApiResponse.of(urls.list(CurrentUser.id()));
    }

    @GetMapping("/{id}")
    public ApiResponse<UrlResponse> get(@PathVariable long id) {
        return ApiResponse.of(urls.get(CurrentUser.id(), id));
    }

    @PutMapping("/{id}")
    public ApiResponse<UrlResponse> update(@PathVariable long id, @RequestBody UpdateUrlRequest request) {
        return ApiResponse.of(urls.update(CurrentUser.id(), id, request));
    }

    @DeleteMapping("/{id}")
    public ApiResponse<Void> delete(@PathVariable long id) {
        urls.delete(CurrentUser.id(), id);
        return ApiResponse.message("URL deleted successfully");
    }

    /**
     * {@code 302}, not {@code 301}: a permanent redirect is cached by the
     * browser, after which clicks stop counting and an edited link no longer
     * takes effect for anyone who followed it once.
     */
    @GetMapping("/go/{shortCode}")
    public ResponseEntity<ApiResponse<UrlResponse>> follow(@PathVariable String shortCode) {
        UrlResponse url = urls.follow(shortCode);
        return ResponseEntity.status(HttpStatus.FOUND)
                .header(HttpHeaders.LOCATION, url.originalUrl())
                .cacheControl(CacheControl.noStore())
                // The destination has no business learning which link was followed.
                .header("Referrer-Policy", "no-referrer")
                .body(ApiResponse.of(url));
    }
}
