package com.refurl.url;

import java.time.LocalDateTime;
import java.util.List;
import java.util.Optional;

import org.springframework.data.jpa.repository.JpaRepository;
import org.springframework.data.jpa.repository.Modifying;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.query.Param;

/**
 * Owner-scoped queries take the owner as an argument, so a link can only be
 * read or changed through a query that already checks who owns it.
 */
public interface UrlRepository extends JpaRepository<Url, Long> {

    Optional<Url> findByIdAndOwnerId(Long id, Long ownerId);

    List<Url> findAllByOwnerIdOrderByCreatedAtDescIdDesc(Long ownerId);

    Optional<Url> findByShortCode(String shortCode);

    boolean existsByShortCodeAndIdNot(String shortCode, Long id);

    long deleteByIdAndOwnerId(Long id, Long ownerId);

    /** One statement, so concurrent clicks are all counted. */
    @Modifying(clearAutomatically = true)
    @Query("update Url u set u.clicks = u.clicks + 1, u.clicksAt = :now where u.shortCode = :shortCode")
    int recordClick(@Param("shortCode") String shortCode, @Param("now") LocalDateTime now);
}
