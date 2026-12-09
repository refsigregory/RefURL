package com.refurl.config;

import java.io.IOException;
import java.time.Clock;
import java.util.List;

import com.refurl.auth.JwtAuthenticationFilter;
import com.refurl.auth.JwtService;
import com.refurl.auth.SharedPasswordEncoder;
import com.refurl.common.ErrorResponse;
import com.refurl.ratelimit.RateLimitFilter;
import com.refurl.ratelimit.RateLimitSettings;

import jakarta.servlet.http.HttpServletResponse;

import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.http.HttpMethod;
import org.springframework.http.HttpStatus;
import org.springframework.http.MediaType;
import org.springframework.security.config.annotation.web.builders.HttpSecurity;
import org.springframework.security.config.annotation.web.configurers.AbstractHttpConfigurer;
import org.springframework.security.config.http.SessionCreationPolicy;
import org.springframework.security.core.userdetails.UserDetailsService;
import org.springframework.security.core.userdetails.UsernameNotFoundException;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.security.web.AuthenticationEntryPoint;
import org.springframework.security.web.SecurityFilterChain;
import org.springframework.security.web.access.AccessDeniedHandler;
import org.springframework.security.web.authentication.UsernamePasswordAuthenticationFilter;
import org.springframework.security.web.header.writers.ReferrerPolicyHeaderWriter.ReferrerPolicy;
import org.springframework.web.cors.CorsConfiguration;
import org.springframework.web.cors.CorsConfigurationSource;
import org.springframework.web.cors.UrlBasedCorsConfigurationSource;
import org.springframework.web.filter.CorsFilter;

import tools.jackson.databind.json.JsonMapper;

/**
 * Stateless bearer-token security. Only the owner-scoped link routes need a
 * token; everything else is public, so an unknown route answers 404 rather
 * than 401.
 */
@Configuration
public class SecurityConfig {

    @Bean
    SecurityFilterChain securityFilterChain(HttpSecurity http, JwtService jwt, JsonMapper json,
            AppProperties properties, RateLimitSettings rateLimit) throws Exception {
        AuthenticationEntryPoint unauthorized = (request, response, e) ->
                writeError(response, json, HttpStatus.UNAUTHORIZED,
                        request.getHeader("Authorization") == null ? "Authentication required" : "Invalid or expired token");
        AccessDeniedHandler forbidden = (request, response, e) ->
                writeError(response, json, HttpStatus.FORBIDDEN, "Forbidden");

        http
                .csrf(AbstractHttpConfigurer::disable)
                .httpBasic(AbstractHttpConfigurer::disable)
                .formLogin(AbstractHttpConfigurer::disable)
                .logout(AbstractHttpConfigurer::disable)
                .requestCache(AbstractHttpConfigurer::disable)
                .sessionManagement(s -> s.sessionCreationPolicy(SessionCreationPolicy.STATELESS))
                .cors(c -> c.configurationSource(cors(properties.allowedOrigins())))
                .headers(h -> h
                        .contentSecurityPolicy(csp -> csp.policyDirectives("default-src 'none'; frame-ancestors 'none'"))
                        .referrerPolicy(r -> r.policy(ReferrerPolicy.NO_REFERRER)))
                .authorizeHttpRequests(auth -> auth
                        .requestMatchers(HttpMethod.POST, "/urls/shorten").permitAll()
                        .requestMatchers(HttpMethod.GET, "/urls/go/*").permitAll()
                        .requestMatchers("/urls", "/urls/**").authenticated()
                        .anyRequest().permitAll())
                .exceptionHandling(e -> e
                        .authenticationEntryPoint(unauthorized)
                        .accessDeniedHandler(forbidden))
                .addFilterBefore(new JwtAuthenticationFilter(jwt, unauthorized),
                        UsernamePasswordAuthenticationFilter.class);

        // After the header and CORS filters, so a 429 still carries the
        // security and CORS headers; before authentication, so a flood of bad
        // tokens is limited too.
        if (rateLimit.enabled()) {
            http.addFilterAfter(new RateLimitFilter(rateLimit, json, Clock.systemUTC()), CorsFilter.class);
        }

        return http.build();
    }

    /** Writes bcrypt and also reads the Argon2id hashes other backends write. */
    @Bean
    PasswordEncoder passwordEncoder() {
        return new SharedPasswordEncoder(12);
    }

    /**
     * Sign-in is handled by {@link com.refurl.auth.AuthService}; this bean only
     * stops Spring Boot from creating a default user with a generated password.
     */
    @Bean
    UserDetailsService noUserDetails() {
        return username -> {
            throw new UsernameNotFoundException(username);
        };
    }

    private static CorsConfigurationSource cors(List<String> allowedOrigins) {
        CorsConfiguration config = new CorsConfiguration();
        config.setAllowedOrigins(allowedOrigins);
        config.setAllowedMethods(List.of("GET", "POST", "PUT", "DELETE", "OPTIONS"));
        config.setAllowedHeaders(List.of("Authorization", "Content-Type"));
        // The client sends its token in a header, so credentials stay off.
        config.setAllowCredentials(false);
        config.setMaxAge(600L);

        UrlBasedCorsConfigurationSource source = new UrlBasedCorsConfigurationSource();
        source.registerCorsConfiguration("/**", config);
        return source;
    }

    private static void writeError(HttpServletResponse response, JsonMapper json, HttpStatus status, String message)
            throws IOException {
        response.setStatus(status.value());
        response.setContentType(MediaType.APPLICATION_JSON_VALUE);
        json.writeValue(response.getOutputStream(), ErrorResponse.of(status, message));
    }
}
